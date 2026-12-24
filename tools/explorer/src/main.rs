//! Internal read-only explorer. All permissions come from the live catalog.
#![forbid(unsafe_code)]
mod snapshot;

use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// A request must name this server by a loopback host, so a page served from
/// another origin cannot reach it through DNS rebinding.
fn loopback_host(request: &str) -> bool {
    let mut headers = request.lines().skip(1).take_while(|line| !line.is_empty());
    let Some(host) = headers.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("host")
            .then(|| value.trim())
    }) else {
        return false;
    };
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    matches!(name, "127.0.0.1" | "localhost" | "::1")
}

fn response<'a>(path: &str, catalog: &'a str) -> (&'static str, &'static str, &'a str) {
    match path {
        "/" => (
            "200 OK",
            "text/html; charset=utf-8",
            include_str!("../web/index.html"),
        ),
        "/app.js" => (
            "200 OK",
            "text/javascript; charset=utf-8",
            include_str!("../web/app.js"),
        ),
        "/style.css" => (
            "200 OK",
            "text/css; charset=utf-8",
            include_str!("../web/style.css"),
        ),
        "/api/catalog" => ("200 OK", "application/json; charset=utf-8", catalog),
        "/health" => ("200 OK", "text/plain; charset=utf-8", "ok\n"),
        _ => ("404 Not Found", "text/plain; charset=utf-8", "not found\n"),
    }
}

/// Time a client has to send its whole request header. A per-read timeout
/// alone would let a client trickle bytes for ever.
const HEADER_DEADLINE: Duration = Duration::from_secs(5);

/// Largest request header served, in bytes.
const HEADER_LIMIT: usize = 8192;

/// Whether a read failed by reaching its timeout: `WouldBlock` on Unix,
/// `TimedOut` on Windows.
fn timed_out(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

fn serve(mut stream: TcpStream, catalog: &str, header_deadline: Duration) -> io::Result<()> {
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut header = Vec::new();
    let mut buffer = [0; 1024];
    let deadline = Instant::now() + header_deadline;
    while !header.windows(4).any(|w| w == b"\r\n\r\n") {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        // No single read may outlast the deadline, and one that reaches it
        // ends the connection as quietly as the check above.
        stream.set_read_timeout(Some(left))?;
        let n = match stream.read(&mut buffer) {
            Ok(n) => n,
            Err(e) => return if timed_out(&e) { Ok(()) } else { Err(e) },
        };
        if n == 0 || header.len() + n > HEADER_LIMIT {
            return Ok(());
        }
        header.extend_from_slice(&buffer[..n]);
    }
    let request = String::from_utf8_lossy(&header);
    let mut line = request.lines().next().unwrap_or("").split_whitespace();
    let method = line.next().unwrap_or("");
    let path = line.next().unwrap_or("").split('?').next().unwrap_or("");
    let (status, mime, body) = if !loopback_host(&request) {
        (
            "421 Misdirected Request",
            "text/plain; charset=utf-8",
            "loopback host only\n",
        )
    } else if method == "GET" || method == "HEAD" {
        response(path, catalog)
    } else {
        (
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            "GET or HEAD only\n",
        )
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'\r\n\r\n",
        body.len()
    )?;
    if method != "HEAD" {
        stream.write_all(body.as_bytes())?;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Mode {
    Serve(u16),
    Export,
}

fn mode(args: &[String]) -> Result<Mode, String> {
    match args {
        [] => Ok(Mode::Serve(3030)),
        [flag, value] if flag == "--port" => value
            .parse()
            .map(Mode::Serve)
            .map_err(|e| format!("--port {value}: {e}")),
        [flag] if flag == "--export-json" => Ok(Mode::Export),
        _ => Err("usage: watad-explorer [--port PORT | --export-json]".into()),
    }
}

/// Connections served at once; past the limit a connection is closed
/// unanswered. Each holds a thread for at most the header deadline plus the
/// write timeout only while the reply fits in the socket's send buffer:
/// `write_all` retries a partial write, and each retry gets the whole write
/// timeout again, so a reader that drains slowly can hold its place longer.
const CONNECTION_LIMIT: usize = 64;

/// One of the `CONNECTION_LIMIT` places, given back when dropped.
struct Place(Arc<AtomicUsize>);

impl Place {
    fn take(live: &Arc<AtomicUsize>, limit: usize) -> Option<Place> {
        live.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < limit).then_some(n + 1)
        })
        .ok()
        .map(|_| Place(Arc::clone(live)))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Local development tool: the catalog is built once, before accepting
/// traffic. One thread per connection keeps an idle socket from stalling the
/// others; reads are bounded in size and time, and connections in number.
/// `live` counts the connections being served.
fn run(listener: TcpListener, catalog: Arc<str>, live: &Arc<AtomicUsize>, limit: usize) {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                // Out of descriptors, say: back off rather than spin.
                eprintln!("connection: {error}");
                thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        let Some(place) = Place::take(live, limit) else {
            continue;
        };
        let catalog = Arc::clone(&catalog);
        let spawned = thread::Builder::new().spawn(move || {
            let _place = place;
            if let Err(error) = serve(stream, &catalog, HEADER_DEADLINE) {
                eprintln!("request: {error}");
            }
        });
        if let Err(error) = spawned {
            eprintln!("connection: {error}");
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let port = match mode(&args)? {
        Mode::Export => {
            println!("{}", snapshot::catalog()?);
            return Ok(());
        }
        Mode::Serve(port) => port,
    };
    let catalog: Arc<str> = snapshot::catalog()?.into();
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))?;
    eprintln!(
        "Watad explorer: http://{} (Ctrl-C to stop)",
        listener.local_addr()?
    );
    run(listener, catalog, &Arc::default(), CONNECTION_LIMIT);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Shutdown;

    /// Sends `request` to `serve` over a loopback socket and returns the reply.
    fn exchange(
        request: &[u8],
        deadline: Duration,
        pause: Option<Duration>,
    ) -> (String, io::Result<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            serve(stream, "CATALOG", deadline)
        });
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        match pause {
            // The server may close mid-request; later writes may then fail.
            Some(pause) => {
                for byte in request {
                    if client.write_all(&[*byte]).is_err() {
                        break;
                    }
                    thread::sleep(pause);
                }
            }
            // An oversized request may be cut off by the server.
            None => {
                let _ = client.write_all(request);
            }
        }
        // End of input: a server waiting on an incomplete header stops here.
        let _ = client.shutdown(Shutdown::Write);
        let mut reply = Vec::new();
        let _ = client.read_to_end(&mut reply);
        (String::from_utf8(reply).unwrap(), server.join().unwrap())
    }

    fn get(request: &str) -> String {
        let (reply, served) = exchange(request.as_bytes(), HEADER_DEADLINE, None);
        served.unwrap();
        reply
    }

    fn split(reply: &str) -> (&str, &str) {
        reply.split_once("\r\n\r\n").expect("complete reply")
    }

    #[test]
    fn routes_serve_the_embedded_assets_and_the_catalog() {
        let catalog = "{}";
        for (path, mime, body) in [
            (
                "/",
                "text/html; charset=utf-8",
                include_str!("../web/index.html"),
            ),
            (
                "/app.js",
                "text/javascript; charset=utf-8",
                include_str!("../web/app.js"),
            ),
            (
                "/style.css",
                "text/css; charset=utf-8",
                include_str!("../web/style.css"),
            ),
            ("/api/catalog", "application/json; charset=utf-8", catalog),
            ("/health", "text/plain; charset=utf-8", "ok\n"),
        ] {
            assert_eq!(response(path, catalog), ("200 OK", mime, body), "{path}");
        }
        for path in ["/rules.js", "/../Cargo.toml", ""] {
            assert_eq!(response(path, catalog).0, "404 Not Found", "{path}");
        }
    }

    #[test]
    fn a_get_returns_headers_and_the_body() {
        let reply = get("GET /api/catalog?x=1 HTTP/1.1\r\nHost: localhost:3030\r\n\r\n");
        let (head, body) = split(&reply);
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
        assert!(head.contains("\r\nContent-Type: application/json; charset=utf-8\r\n"));
        assert!(head.contains("\r\nContent-Length: 7\r\n"));
        assert!(head.contains("\r\nX-Content-Type-Options: nosniff\r\n"));
        assert!(head.contains("script-src 'self'"));
        assert_eq!(body, "CATALOG");
    }

    #[test]
    fn head_omits_the_body_and_other_methods_are_refused() {
        let reply = get("HEAD /health HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        let (head, body) = split(&reply);
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(head.contains("\r\nContent-Length: 3\r\n"));
        assert_eq!(body, "");
        let reply = get("POST /health HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"));
        assert_eq!(split(&reply).1, "GET or HEAD only\n");
    }

    #[test]
    fn a_foreign_host_is_refused() {
        let reply = get("GET /api/catalog HTTP/1.1\r\nHost: evil.example\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 421 Misdirected Request\r\n"));
        assert!(!reply.contains("CATALOG"));
    }

    #[test]
    fn incomplete_oversized_and_slow_requests_get_no_reply() {
        assert_eq!(get("GET /health HTTP/1.1\r\nHost: localhost\r\n"), "");
        // A header of exactly HEADER_LIMIT bytes is served; one byte more is not.
        let sized = |len: usize| {
            let head = "GET /health HTTP/1.1\r\nHost: localhost\r\nX: ";
            let pad = "a".repeat(len - head.len() - 4);
            format!("{head}{pad}\r\n\r\n")
        };
        assert_eq!(sized(HEADER_LIMIT).len(), HEADER_LIMIT);
        assert!(get(&sized(HEADER_LIMIT)).starts_with("HTTP/1.1 200 OK"));
        assert_eq!(get(&sized(HEADER_LIMIT + 1)), "");
        // Within the deadline a byte-by-byte request is answered; past it, not.
        let request = b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let slow = Some(Duration::from_millis(20));
        let (reply, served) = exchange(request, Duration::from_secs(5), slow);
        served.unwrap();
        assert!(reply.starts_with("HTTP/1.1 200 OK"));
        let (reply, served) = exchange(request, Duration::from_millis(200), slow);
        assert_eq!(reply, "");
        served.unwrap();
    }

    #[test]
    fn only_a_timeout_is_quiet() {
        assert!(timed_out(&io::ErrorKind::WouldBlock.into()));
        assert!(timed_out(&io::ErrorKind::TimedOut.into()));
        assert!(!timed_out(&io::ErrorKind::ConnectionReset.into()));
    }

    #[test]
    fn a_late_byte_does_not_extend_the_deadline() {
        let deadline = Duration::from_millis(500);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let start = Instant::now();
            (serve(stream, "CATALOG", deadline), start.elapsed())
        });
        let mut client = TcpStream::connect(address).unwrap();
        client.write_all(b"G").unwrap();
        thread::sleep(deadline - Duration::from_millis(100));
        // Then silence: a read timeout reset to the whole deadline here would
        // keep the server waiting until nearly twice the deadline.
        client.write_all(b"E").unwrap();
        let (served, elapsed) = server.join().unwrap();
        served.unwrap();
        assert!(
            elapsed < deadline + Duration::from_millis(250),
            "{elapsed:?}"
        );
    }

    /// Sends a GET for /health on a new connection and returns the reply,
    /// empty if the server closed the connection without one.
    fn health(address: std::net::SocketAddr) -> String {
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let _ = client.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let mut reply = Vec::new();
        let _ = client.read_to_end(&mut reply);
        String::from_utf8(reply).unwrap()
    }

    #[test]
    fn connections_past_the_limit_are_closed_until_a_place_frees() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let live = Arc::new(AtomicUsize::new(0));
        let served = Arc::clone(&live);
        thread::spawn(move || run(listener, "CATALOG".into(), &served, 1));
        let until = |n: usize| {
            let start = Instant::now();
            while live.load(Ordering::Acquire) != n {
                assert!(start.elapsed() < Duration::from_secs(5), "never {n} live");
                thread::sleep(Duration::from_millis(5));
            }
        };
        let idle = TcpStream::connect(address).unwrap();
        // The idle connection holds the only place, well inside its deadline.
        until(1);
        assert_eq!(health(address), "");
        assert_eq!(live.load(Ordering::Acquire), 1);
        drop(idle);
        until(0);
        assert!(health(address).ends_with("ok\n"));
    }

    #[test]
    fn places_are_counted_and_given_back() {
        let live = Arc::new(AtomicUsize::new(0));
        let first = Place::take(&live, 2).unwrap();
        let second = Place::take(&live, 2).unwrap();
        assert!(Place::take(&live, 2).is_none());
        assert_eq!(live.load(Ordering::Acquire), 2);
        drop(first);
        assert_eq!(live.load(Ordering::Acquire), 1);
        let third = Place::take(&live, 2).unwrap();
        drop((second, third));
        assert_eq!(live.load(Ordering::Acquire), 0);
    }

    #[test]
    fn an_idle_connection_does_not_stall_another() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            run(
                listener,
                "CATALOG".into(),
                &Arc::default(),
                CONNECTION_LIMIT,
            )
        });
        let _idle = TcpStream::connect(address).unwrap();
        let start = Instant::now();
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        client
            .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut reply = String::new();
        client.read_to_string(&mut reply).unwrap();
        assert!(reply.ends_with("\r\n\r\nok\n"), "{reply}");
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn arguments_select_the_mode() {
        let args = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(mode(&args(&[])), Ok(Mode::Serve(3030)));
        assert_eq!(mode(&args(&["--port", "3031"])), Ok(Mode::Serve(3031)));
        assert_eq!(mode(&args(&["--export-json"])), Ok(Mode::Export));
        assert!(mode(&args(&["--port", "x"])).is_err());
        assert!(mode(&args(&["--port"])).is_err());
        assert!(mode(&args(&["--other"])).is_err());
        // A value after any other flag is not a port.
        assert!(mode(&args(&["--other", "3031"])).is_err());
    }

    #[test]
    fn only_loopback_hosts_are_served() {
        for host in [
            "127.0.0.1:3030",
            "localhost:3030",
            "[::1]:3030",
            "localhost",
        ] {
            assert!(loopback_host(&format!(
                "GET / HTTP/1.1\r\nHost: {host}\r\n\r\n"
            )));
        }
        for host in ["evil.example:3030", "127.0.0.1.evil.example", "[::2]:3030"] {
            assert!(!loopback_host(&format!(
                "GET / HTTP/1.1\r\nHost: {host}\r\n\r\n"
            )));
        }
        assert!(!loopback_host("GET / HTTP/1.1\r\n\r\n"));
        // A Host line after the blank line is body, not header.
        assert!(!loopback_host(
            "GET / HTTP/1.1\r\nX: y\r\n\r\nHost: localhost\r\n"
        ));
    }
}
