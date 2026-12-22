#!/usr/bin/env bash
# fwlock: führt einen Befehl unter einer benannten Sperre dieses Rechners aus.
# Wofür: App-Läufe über tauri-driver (fester Port 4444/4445) dürfen auf einem Rechner nicht
# parallel laufen. Die Sperre liegt unter $FWT_HOME/locks (Standard ~/fwt-tools/locks).
#
# Aufruf aus einem Worktree:  bash tools/autopilot/fwlock.sh app <befehl> [args...]
set -u
name=${1:?Name der Sperre fehlt}; shift
FWT_HOME=${FWT_HOME:-$HOME/fwt-tools}
mkdir -p "$FWT_HOME/locks"
LOCK="$FWT_HOME/locks/$name.lock"

waited=0
until mkdir "$LOCK" 2>/dev/null; do
  if [ -f "$LOCK/owner" ]; then
    read -r opid _ < "$LOCK/owner" || opid=""
    if [ -n "$opid" ] && ! kill -0 "$opid" 2>/dev/null; then
      echo "fwlock: entferne verwaiste Sperre ($(cat "$LOCK/owner" 2>/dev/null))" >&2
      rm -rf "$LOCK"
      continue
    fi
  fi
  if [ $((waited % 60)) -eq 0 ]; then
    echo "fwlock: warte auf Sperre $name von $(cat "$LOCK/owner" 2>/dev/null)" >&2
  fi
  sleep 5
  waited=$((waited + 5))
done
echo "$$ $(date +%s) $(pwd)" > "$LOCK/owner"
trap 'rm -rf "$LOCK"' EXIT
trap 'exit 130' INT TERM

"$@"
