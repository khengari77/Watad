//! `watad-eval`: measures text → beats → meter against a gold file. See
//! `tools/eval/README.md`.
#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    match watad_eval::run(std::env::args().skip(1), &mut std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("watad-eval: {e}");
            ExitCode::FAILURE
        }
    }
}
