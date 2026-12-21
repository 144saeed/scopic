#!/usr/bin/env bash
# Live demo of ScOpic (`just demo-live`): serves a scratch copy of examples/showcase
# and edits it step by step, so the browser shows in-place updates and drift.
# The repository itself is never modified.
set -euo pipefail

port="${PORT:-4747}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cargo build -q --release -p scopic-cli --manifest-path "$root/Cargo.toml"
bin="$root/target/release/scopic"

scratch="$(mktemp -d "${TMPDIR:-/tmp}/scopic-demo.XXXXXX")"
cp -R "$root/examples/showcase/." "$scratch/"
rm -rf "$scratch/.scopic/dist"
heat="$scratch/src/heat.rs"
loop_md="$scratch/.scopic/time-loop.md"

# The log lives outside the scratch tree: a file the watcher can see would trigger a
# rebuild on every line the server writes.
log="$(mktemp "${TMPDIR:-/tmp}/scopic-demo-serve.XXXXXX")"
"$bin" --map "$scratch" serve --port "$port" >"$log" 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true; echo; echo "Scratch copy kept at $scratch"' EXIT
sleep 1.5

url="http://127.0.0.1:$port/#/time-loop"
(xdg-open "$url" || open "$url") >/dev/null 2>&1 || true

bold=$'\e[1m'; dim=$'\e[2m'; off=$'\e[0m'
step() {
  echo
  echo "${bold}$1${off}"
  echo "${dim}$2${off}"
  read -r -p "  ↵ to do it… " _
}
done_() { echo "  ✓ $1"; sleep 0.6; tail -n 1 "$log" | sed 's/^/  server: /'; }

echo "${bold}ScOpic live tour${off}  —  $url"
echo "Keep the browser on the \"Inside the Time Loop\" page and scroll a little."

step "1/6  Edit the prose" \
     "A sentence is appended to the Port. The page updates in place: no reload, same scroll position."
printf '\nThis sentence was added while the page was open.\n' >>"$loop_md"
done_ "time-loop.md edited"

step "2/6  Change the stencil (2.0 → 2.5)" \
     "The code under the inner-loop region changed. Its badge turns CHANGED; so does ftcs_step on the Implementation page."
perl -pi -e 's/- 2\.0 \* u\[i\]/- 2.5 * u[i]/' "$heat"
done_ "heat.rs: stencil coefficient changed"

step "3/6  Review it" \
     "In the browser, click «Mark reviewed» on both CHANGED anchors. The badges go back to FRESH and scop.lock records the new code. (Not clicked? ↵ anyway and the tour acknowledges them from the CLI.)"
changed="$("$bin" --map "$scratch" check --format json 2>/dev/null | python3 -c 'import json,sys; print(json.load(sys.stdin)["drift"]["changed"])' || echo 0)"
if [ "$changed" != "0" ]; then
  "$bin" --map "$scratch" check --ack-all >/dev/null 2>&1 || true
  done_ "acknowledged from the CLI (scopic check --ack-all)"
else
  done_ "reviewed in the browser"
fi

step "4/6  Rename ftcs_step → ftcs_update" \
     "The function keeps its body, so ScOpic finds it again by body hash: MOVED, with the new name shown. solve calls it, so solve's own code changed: CHANGED."
perl -pi -e 's/\bftcs_step\b/ftcs_update/g' "$heat"
done_ "heat.rs: function renamed"

step "5/6  Insert lines above the loops" \
     "Everything shifts down three lines. Symbol anchors don't care; the region anchor slides with its code and reports where it went."
perl -0pi -e 's/(\/\/\/ Uniform grid)/\/\/ Added during the demo:\n\/\/ these three lines push\n\/\/ the rest of the file down.\n$1/' "$heat"
done_ "heat.rs: three lines inserted"

step "6/6  Ask the CLI" \
     "The same verdict on the command line, as CI would see it (\`scopic check\` never writes)."
"$bin" --map "$scratch" check || true

echo
echo "Try next:  $bin --map $scratch check --fix-moved   (rewrites the moved anchors in the Port files)"
read -r -p "↵ to stop the server… " _
