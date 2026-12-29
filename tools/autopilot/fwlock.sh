#!/usr/bin/env bash
# fwlock: führt einen Befehl unter einer benannten Sperre dieses Rechners aus.
# Die Sperre liegt unter $FWT_HOME/locks (Standard ~/fwt-tools/locks).
#
# Wofür: App-Läufe über tauri-driver (Name `app`). Sie werden je Port gesperrt statt je Rechner
# (#506): FORMWERK_E2E_DRIVER_PORT nennt den Port von tauri-driver (ohne Variable 4444), der
# native Treiber nimmt den nächsten, die Sperre heißt app-<port>. Jede Lane rechnet ihren Port
# als FWT_E2E_PORT_BASE (Rechner-Datei) + 2 × Lane-Index (a=0 … d=3), bei Basis 4444 also
# a = 4444, b = 4446, c = 4448, d = 4450. Ein Lauf auf 4444 hält zusätzlich die Sperre `app`:
# die nimmt das frühere fwlock.sh, das immer auf 4444 läuft und noch in Branches ohne #506 liegt.
#
# Aufruf aus einem Worktree:  bash tools/autopilot/fwlock.sh app <befehl> [args...]
# Lane b:  FORMWERK_E2E_DRIVER_PORT=4446 bash tools/autopilot/fwlock.sh app <befehl> [args...]
set -u
name=${1:?Name der Sperre fehlt}; shift
FWT_HOME=${FWT_HOME:-$HOME/fwt-tools}
mkdir -p "$FWT_HOME/locks"

case "$name" in
  app)
    port=${FORMWERK_E2E_DRIVER_PORT:-4444}
    if ! [[ $port =~ ^[0-9]{1,5}$ ]] || ((10#$port < 1 || 10#$port > 65534)); then
      echo "fwlock: FORMWERK_E2E_DRIVER_PORT ist kein Port von 1 bis 65534: „$port“" >&2
      exit 2
    fi
    port=$((10#$port))
    names=("app-$port")
    # Immer `app` zuerst, damit sich zwei Läufe nicht gegenseitig blockieren.
    if ((port == 4444)); then names=(app "${names[@]}"); fi
    ;;
  app-*)
    echo "fwlock: Aufruf mit dem Namen app; den Port nennt FORMWERK_E2E_DRIVER_PORT" >&2
    exit 2
    ;;
  *) names=("$name") ;;
esac

held=()
release() { ((${#held[@]})) && rm -rf "${held[@]}"; held=(); }
trap release EXIT
trap 'exit 130' INT TERM

for name in "${names[@]}"; do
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
  held+=("$LOCK")
done

"$@"
