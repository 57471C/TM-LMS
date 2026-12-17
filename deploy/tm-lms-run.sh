#!/bin/sh
# Runs the release binary and starts it again after an update.
# The server writes run/restart-requested and exits when systemctl restart is unavailable.
set -eu
cd "$(dirname "$0")/.."
ROOT=$(pwd)
FLAG="$ROOT/run/restart-requested"
BIN="$ROOT/server/target/release/tm-lms"
mkdir -p "$ROOT/run"
while true; do
	status=0
	"$BIN" || status=$?
	if [ -f "$FLAG" ]; then
		rm -f "$FLAG"
		continue
	fi
	exit "$status"
done
