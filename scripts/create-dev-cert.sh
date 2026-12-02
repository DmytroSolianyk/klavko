#!/usr/bin/env bash
# Creates a local self-signed code-signing identity "Klavko Dev" in the login
# keychain. Signing every build with the same identity lets macOS keep the
# Accessibility / Input Monitoring permissions across rebuilds.
#
# Nothing leaves this Mac; the certificate is trusted by nobody. To remove it:
# Keychain Access → login → My Certificates → "Klavko Dev" → Delete.
set -euo pipefail

NAME="Klavko Dev"
# System LibreSSL: Homebrew OpenSSL 3 writes PKCS12 files that Keychain cannot read.
OPENSSL=/usr/bin/openssl
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "\"$NAME\" already exists in the login keychain."
  exit 0
fi

work=$(mktemp -d)
cleanup() { rm -f "$work"/key.pem "$work"/cert.pem "$work"/id.p12 "$work"/openssl.cnf; rmdir "$work"; }
trap cleanup EXIT

cat > "$work/openssl.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF

pass=$("$OPENSSL" rand -hex 16)
"$OPENSSL" req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/openssl.cnf" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
"$OPENSSL" pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -name "$NAME" \
  -out "$work/id.p12" -passout "pass:$pass" 2>/dev/null
security import "$work/id.p12" -k "$KEYCHAIN" -P "$pass" -T /usr/bin/codesign >/dev/null

echo "Created \"$NAME\". The first signing may ask to allow codesign to use the key: choose Always Allow."
