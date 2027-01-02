#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
export HOME="$root" SMIDVI_DIR="$root/app" SMIDVI_LANG="" LANG=C
for lang in en nl de fr es; do
  choice=1; expected='Stopped before installation.'
  if [ "$lang" = nl ]; then choice=2; expected='Gestopt voor de installatie.'; fi
  case "$lang" in
    de) choice=3; expected='Vor der Installation abgebrochen.' ;;
    fr) choice=4; expected='Arrêté avant l’installation.' ;;
    es) choice=5; expected='Detenido antes de la instalación.' ;;
  esac
  printf '%s\n\n\n\n' "$choice" | timeout 8 script -qec 'bash install.sh --fresh' /dev/null >"$root/transcript"
  grep -Fq "$expected" "$root/transcript"
  test ! -e "$SMIDVI_DIR/settings"
done
# The production proxy may already own 8791 on this host.
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("",0)); print(s.getsockname()[1])')
printf '2\n2\n1\n3\nsmidvi.example.com\n192.0.2.10\n198.51.100.20\n%s\n1\n' "$port" | timeout 8 script -qec 'bash install.sh --fresh' /dev/null >"$root/proxy-transcript"
grep -Fq "poort $port" "$root/proxy-transcript"
grep -Fq "via proxy 192.0.2.10 (luistert op http://198.51.100.20:$port)" "$root/proxy-transcript"
grep -Fq 'Gestopt voor de installatie.' "$root/proxy-transcript"
test ! -e "$SMIDVI_DIR/settings"
mkdir "$SMIDVI_DIR/data"
if bash install.sh --yes --fresh >"$root/message" 2>&1; then exit 1; fi
grep -q 'Data already exists' "$root/message"
export SMIDVI_DIR="$root/other"
source <(sed '$d' install.sh)
need_docker() { DOCKER=(fake_docker); }
fake_docker() { if [ "$1" = volume ]; then echo smidvi-data; fi; }
if (main --yes --fresh) >"$root/message" 2>&1; then exit 1; fi
grep -q 'Docker still holds' "$root/message"
DOCKER=(true)
ip() { echo "$route"; }
for route in 10.128.0.0/9 10.212.0.0/15 10.0.0.0/8; do
  if (free_net) >/dev/null 2>&1; then exit 1; fi
done
route='10.213.80.0/23 10.213.82.128/25 10.213.83.1'
test "$(free_net)" = 10.213.84
route='10.213.0.0/18'
test "$(free_net)" = 10.213.80
echo 'OK: English, Dutch, German, French and Spanish, cancel, disk, Docker and network overlap'
echo 'PROJECT=another' >"$SMIDVI_DIR/settings.old"
if (main --yes) >"$root/message" 2>&1; then exit 1; fi
grep -q 'Docker still holds' "$root/message"
echo 'OK: foreign project blocked'
