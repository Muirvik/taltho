#!/usr/bin/env bash
# Offline installer regression test. Use a real local server and a private
# replacement for the user service manager. No root, Docker or AI accounts.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
export HOME="$root/Home folder" SMIDVI_DIR="$root/My Smidvi" SMIDVI_PROJECT=smidvi-local-qa
export XDG_CONFIG_HOME="$HOME/.config" PATH="$root/bin:$PATH" SMIDVI_LANG=en
src="$root/Local release"
link=$HOME/.local/bin/smidvi
legacy_link=$HOME/.local/bin/smidvi-server
mkdir -p "$src"/{deploy,web/dist,target/release} "$HOME" "$root/bin"
cleanup() {
  "$root/bin/systemctl" --user stop || true
  rm -rf -- "$root"
}
trap cleanup EXIT
cp install.sh "$src/"
cp deploy/{compose.shielded.yml,smidvi-full.toml} "$src/deploy/"
cp target/release/smidvi "$src/target/release/"
touch "$src/web/dist/index.html"
echo 1.2.3 >"$src/RELEASE"
cat >"$root/bin/systemctl" <<'STUB'
#!/usr/bin/env bash
set -eu
dir="$HOME/../My Smidvi"
pid="$HOME/server.pid"
case "$2" in
  start)
    # Like systemd: starting a running service does nothing.
    if [ -s "$pid" ] && [ -L "/proc/$(cat "$pid")/exe" ]; then exit 0; fi
    if [ -f "$HOME/fail" ]; then
      echo changed > "$dir/data/marker"
      rm "$HOME/fail"
      exit 1
    fi
    "$dir/app/target/release/smidvi" serve "$dir/smidvi.toml" </dev/null 9>&- >"$HOME/log" 2>&1 &
    echo $! >"$pid" ;;
  stop|disable)
    if [ -e "$HOME/no-stop" ]; then exit 1; fi
    if [ -s "$pid" ]; then
      p=$(cat "$pid")
      if [ "$(readlink "/proc/$p/exe" || true)" = "$(realpath "$dir/app/target/release/smidvi")" ]; then
        kill -TERM "$p"
        for _ in {1..100}; do [ -L "/proc/$p/exe" ] || break; sleep .05; done
      fi
      rm "$pid"
    fi ;;
  daemon-reload)
    if [ -f "$HOME/interrupt" ]; then rm "$HOME/interrupt"; kill -TERM "$PPID"; fi ;;
  is-active) [ -s "$pid" ] || exit 3 ;;
  enable) ;;
  *) exit 2 ;;
esac
STUB
chmod +x "$root/bin/systemctl"
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
n=0
ok() { n=$((n+1)); echo "ok $n $*"; }
run() { bash "$src/install.sh" "$@" --yes --programs no >"$root/out" 2>&1; }
manage() { env -u SMIDVI_DIR "$link" "$@" --yes >"$root/out" 2>&1; }
fails() { if "$@"; then echo "Unexpected success: $*"; exit 1; fi; }
alive() { curl --noproxy '*' -fsS "http://127.0.0.1:$port/health" >/dev/null; }
install_local() { run install --place pc --rights full --port "$port"; }
SMIDVI_PROJECT='bad.*' fails install_local
test ! -e "$SMIDVI_DIR/settings"; ok 'reject an invalid project name'
touch "$HOME/interrupt"
fails install_local
test ! -e "$SMIDVI_DIR/settings"; ok 'interrupted first install can be retried'
install_local
alive; ok 'install with spaces'
echo original >"$SMIDVI_DIR/data/marker"
fails install_local
alive; ok 'second install refused'
manage backup
alive; ok 'backup and restart from custom folder'
printf '#!/bin/sh\nexit 1\n' >"$root/bin/gzip"
chmod +x "$root/bin/gzip"
fails manage backup
fails run update
rm "$root/bin/gzip"
alive; grep -qx original "$SMIDVI_DIR/data/marker"
! compgen -G "$SMIDVI_DIR/backups/*.part" >/dev/null || exit 1
ok 'a broken backup cannot replace data or leave the service stopped'
manage stop
manage backup
[ ! -f "$HOME/server.pid" ]; ok 'backup leaves stopped service off'
manage start
touch "$HOME/no-stop"
fails run update
rm "$HOME/no-stop"
alive; ok 'failed stop blocks update'
echo invalid >"$src/RELEASE"
fails run update
grep -q 'Unknown target version' "$root/out"
alive; ok 'unknown update refused before stop'
echo 2.3.4 >"$src/RELEASE"
touch "$SMIDVI_DIR/backups/zzz.tar.gz" "$HOME/fail"
fails run update
alive; grep -qx original "$SMIDVI_DIR/data/marker"; ok 'failed start restores this backup'
touch "$HOME/interrupt"
fails run update
alive; grep -qx original "$SMIDVI_DIR/data/marker"; ok 'interrupted update rolls back'
ln -sfn "$SMIDVI_DIR/app/install.sh" "$legacy_link"
for _ in {1..3}; do manage backup; done
run update
grep -Fq 'Smidvi 1.2.3 → 2.3.4' "$root/out"
grep -Fq 'Updated to Smidvi 2.3.4.' "$root/out"
ok 'old and new versions come from packages'
alive; copies=("$SMIDVI_DIR"/backups/[0-9]*.tar.gz)
[ "${#copies[@]}" = 5 ]; test -e "$SMIDVI_DIR/backups/zzz.tar.gz"
test -L "$link"; test ! -L "$legacy_link"; ok 'update rotates installer archives and migrates legacy CLI symlink'
# Simulate a real update started from the previous smidvi-server script, which left only smidvi-server behind.
rm -f "$link"
ln -sfn "$SMIDVI_DIR/app/install.sh" "$legacy_link"
env -u SMIDVI_DIR "$legacy_link" status >"$root/out" 2>&1
test -L "$link"; test ! -L "$legacy_link"
manage status
ok 'legacy smidvi-server invocation migrates cleanly to smidvi'
# Unrelated files in ~/.local/bin must never be overwritten or deleted, and a conflict on smidvi keeps a working smidvi-server link.
rm -f "$link" "$legacy_link"
printf '#!/bin/sh\necho foreign\n' >"$link"
chmod +x "$link"
ln -sfn "$SMIDVI_DIR/app/install.sh" "$legacy_link"
run update
test -f "$link" && test ! -L "$link" && grep -q foreign "$link"
test -L "$legacy_link" && [ "$(readlink -- "$legacy_link")" = "$SMIDVI_DIR/app/install.sh" ]
grep -q "$legacy_link" "$root/out"
env -u SMIDVI_DIR "$legacy_link" status >"$root/out" 2>&1
test -L "$legacy_link" && [ "$(readlink -- "$legacy_link")" = "$SMIDVI_DIR/app/install.sh" ]
grep -q "$legacy_link" "$root/out"
rm -f "$legacy_link"
printf '#!/bin/sh\necho foreign-legacy\n' >"$legacy_link"
chmod +x "$legacy_link"
run update
test -f "$link" && test ! -L "$link" && grep -q foreign "$link"
test -f "$legacy_link" && test ! -L "$legacy_link" && grep -q foreign-legacy "$legacy_link"
grep -q "$SMIDVI_DIR/app/install.sh" "$root/out"
rm -f "$link" "$legacy_link"
ln -sfn "$SMIDVI_DIR/app/install.sh" "$link"
ok 'command_link protects unrelated binaries and preserves working smidvi-server on conflict'
manage uninstall
test ! -L "$link"; grep -qx original "$SMIDVI_DIR/data/marker"; ok 'keep data'
# Simulate an orphan CLI symlink left behind before explicit erase.
ln -sfn "$SMIDVI_DIR/app/install.sh" "$legacy_link"
run uninstall --erase-data
test ! -e "$SMIDVI_DIR"; test ! -L "$legacy_link"; ok 'orphan erase removes lingering Smidvi CLI symlink'
install_local
alive; test -L "$link"; ok 'reinstall after erase'
manage uninstall --erase-data
test ! -e "$SMIDVI_DIR"; test ! -L "$link"; ok 'explicit erase'
