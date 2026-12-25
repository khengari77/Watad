#!/usr/bin/env bash
# Runs the examples and copies of the README quick-start commands, so the
# documented entry points keep working. Each command must exit 0; on failure its
# output is printed.
set -euo pipefail
cd "$(dirname "$0")/.."

run() {
  echo "+ $*"
  local out
  if ! out=$("$@" 2>&1); then
    printf '%s\n' "$out"
    echo "smoke: command failed: $*" >&2
    exit 1
  fi
}

run cargo run -q --locked -p watad-matcher --example scan
run cargo run -q --locked -p watad-qasida --example poem
run cargo run -q --locked -p watad-cli -- meters
run cargo run -q --locked -p watad-cli -- example الهزج
run cargo run -q --locked -p watad-cli -- scan '//0/0/0 //0/0/0' '//0/0/0 //0/0/0' --meter الهزج
run cargo run -q --locked -p watad-cli -- scan-text 'قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ' 'بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ'
run cargo run -q --locked -p watad-cli -- scan-text --skeleton 'طويل له دون البحور فضائل' 'فعولن مفاعيلن فعولن مفاعل'
run cargo run -q --locked -p watad-eval

poem=$(mktemp)
cert=$(mktemp)
trap 'rm -f "$poem" "$cert"' EXIT
run cargo run -q --locked -p watad-cli -- scan '//0/0 //0/0/0 //0/0 //0//0' '//0/0 //0/0/0 //0/ //0//0' --emit-cert "$cert"
run cargo run -q --locked -p watad-cli -- verify "$cert"
run cargo run -q --locked -p watad-cli -- scan-text 'قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ' 'بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ' --emit-cert "$cert"
run cargo run -q --locked -p watad-cli -- verify "$cert"
printf '%s\n' \
  '//0/0/0 //0/0/0 | //0/0/0 //0/0/0' \
  '//0/0/0 //0/0/0 | //0/0/0 //0/0/0' > "$poem"
run cargo run -q --locked -p watad-cli -- poem "$poem" --meter الهزج
