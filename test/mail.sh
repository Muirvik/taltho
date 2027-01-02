#!/bin/sh
# Starts a throwaway mail server (GreenMail) with its own certificate and runs test/mail.mjs.
# sh test/mail.sh [path of the smidvi program]. Needs Docker and openssl.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
program=${1:-target/debug/smidvi}
dir=$(mktemp -d)
name="smidvi-qa-mail-$$"
trap 'docker rm -f "$name" >/dev/null 2>&1 || true; rm -rf "$dir"' EXIT INT TERM
cd "$dir"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=Smidvi test CA" -keyout ca.key -out ca.pem \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" 2>/dev/null
openssl req -newkey rsa:2048 -nodes -subj "/CN=localhost" -keyout server.key -out server.csr 2>/dev/null
printf 'subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' > ext
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 -extfile ext -out server.pem 2>/dev/null
openssl pkcs12 -export -inkey server.key -in server.pem -certfile ca.pem -passout pass:changeit -out store.p12
chmod 644 store.p12
docker create --name "$name" -p 127.0.0.1::3993 -p 127.0.0.1:13465:3465 \
  -e GREENMAIL_OPTS="-Dgreenmail.setup.test.all -Dgreenmail.hostname=0.0.0.0 -Dgreenmail.users=sam:geheim123@example.test -Dgreenmail.users.login=email -Dgreenmail.tls.keystore.file=/home/greenmail/store.p12 -Dgreenmail.tls.keystore.password=changeit" \
  greenmail/standalone:2.1.4 >/dev/null
docker cp store.p12 "$name:/home/greenmail/store.p12" >/dev/null
docker start "$name" >/dev/null
port() { docker port "$name" "$1/tcp" | head -1 | sed 's/.*://'; }
export IMAP_PORT=$(port 3993) SMTP_PORT=$(port 3465) SSL_CERT_FILE="$dir/ca.pem"
cd "$here/.."
# Docker opens the ports before the mail server listens behind them.
for port in "$IMAP_PORT" "$SMTP_PORT"; do
  n=0
  until (sleep 0.4; echo) | timeout 2 openssl s_client -quiet -connect "localhost:$port" -CAfile "$SSL_CERT_FILE" 2>/dev/null | grep -qE 'OK|220'; do
    n=$((n + 1)); [ "$n" -lt 30 ] || { echo "the mail server does not start"; exit 1; }
    sleep 0.3
  done
done
node "$here/mail.mjs" "$program"
