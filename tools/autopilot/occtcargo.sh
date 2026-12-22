#!/usr/bin/env bash
# occtcargo: cargo im eigenen Target-Ordner des Worktrees (<worktree>/target), mit dem schon
# gebauten OpenCascade aus der Rechner-Datei statt eines neuen Builds (~50 min), und höchstens
# FWT_CARGO_SLOTS Läufe gleichzeitig auf diesem Rechner.
#
# Rechner-Datei: $FWT_HOME/rechner.env (Standard ~/fwt-tools/rechner.env), Vorlage
# tools/autopilot/rechner.env.example. third_party/opencascade-sys/build.rs liest
# FORMWERK_OCCT_ROOT und überspringt dann den Build von occt-sys (third_party/README.md).
#
# Aufruf aus einem Worktree:  bash tools/autopilot/occtcargo.sh test -p project-kernel
# OpenCascade einmal neu bauen (z. B. erster Build auf ARM64):  FWT_OCCT_BUILD=1 bash … build
set -u
FWT_HOME=${FWT_HOME:-$HOME/fwt-tools}
if [ -f "$FWT_HOME/rechner.env" ]; then
  set -a; . "$FWT_HOME/rechner.env"; set +a
fi

unset CARGO_TARGET_DIR
if [ "${FWT_OCCT_BUILD:-0}" = 1 ]; then
  unset FORMWERK_OCCT_ROOT
elif [ -z "${FORMWERK_OCCT_ROOT:-}" ] || [ ! -d "$FORMWERK_OCCT_ROOT" ]; then
  echo "occtcargo: FORMWERK_OCCT_ROOT fehlt oder existiert nicht (${FORMWERK_OCCT_ROOT:-leer})." >&2
  echo "occtcargo: In $FWT_HOME/rechner.env setzen, oder mit FWT_OCCT_BUILD=1 OpenCascade neu bauen." >&2
  exit 2
fi
export FORMWERK_OCCT_ROOT

# Client-ID und Secret der OAuth App „Formwerk“ (option_env! in crates/remote-github). Ohne sie
# baut cargo eine App ohne GitHub-Anbindung und überschreibt still das funktionierende Binary.
oauth_env=${FWT_OAUTH_ENV:-$FWT_HOME/github-oauth.env}
if [ -f "$oauth_env" ]; then
  set -a; . "$oauth_env"; set +a
fi

root=$(git rev-parse --show-toplevel) || exit 1
cd "$root" || exit 1

# Zählender Semaphor: ein Platz ist ein Ordner locks/cargo-<i>; mkdir ist atomar.
slots=${FWT_CARGO_SLOTS:-4}
lockroot="$FWT_HOME/locks"
mkdir -p "$lockroot"
slot=""
release() { [ -n "$slot" ] && rm -rf "$slot"; slot=""; }
trap release EXIT
trap 'release; exit 130' INT TERM

waited=0
while [ -z "$slot" ]; do
  for i in $(seq 1 "$slots"); do
    d="$lockroot/cargo-$i"
    # Verwaister Platz: Besitzer läuft nicht mehr, oder ohne owner-Datei älter als 1 min.
    if [ -f "$d/owner" ]; then
      read -r opid _ < "$d/owner" || opid=""
      if [ -n "$opid" ] && ! kill -0 "$opid" 2>/dev/null; then
        rm -rf "$d"
      fi
    elif [ -d "$d" ] && [ -n "$(find "$d" -maxdepth 0 -mmin +1 2>/dev/null)" ]; then
      rm -rf "$d"
    fi
    if mkdir "$d" 2>/dev/null; then
      echo "$$ $(date +%s) $root" > "$d/owner"
      slot=$d
      break
    fi
  done
  if [ -z "$slot" ]; then
    if [ $((waited % 300)) -eq 0 ]; then
      echo "occtcargo: alle $slots Plätze belegt, warte …" >&2
    fi
    sleep 5
    waited=$((waited + 5))
  fi
done

cargo "$@"
status=$?
release
exit $status
