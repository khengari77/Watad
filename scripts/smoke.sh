#!/usr/bin/env bash
# Runs the examples and the README quick-start commands, so the documented
# entry points keep working. Each command must exit 0.
set -euo pipefail
cd "$(dirname "$0")/.."

run() {
  echo "+ $*"
  "$@" > /dev/null
}

run cargo run -q --locked -p watad-matcher --example scan
run cargo run -q --locked -p watad-qasida --example poem
run cargo run -q --locked -p watad-cli -- meters
run cargo run -q --locked -p watad-cli -- example الهزج
run cargo run -q --locked -p watad-cli -- scan '//0/0/0 //0/0/0' '//0/0/0 //0/0/0' --meter الهزج

poem=$(mktemp)
trap 'rm -f "$poem"' EXIT
printf '%s\n' \
  '//0/0/0 //0/0/0 | //0/0/0 //0/0/0' \
  '//0/0/0 //0/0/0 | //0/0/0 //0/0/0' > "$poem"
run cargo run -q --locked -p watad-cli -- poem "$poem" --meter الهزج
