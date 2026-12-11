#!/usr/bin/env bash
# One-time setup of the release signing (maintainer only), see docs/updates.md:
#  1. creates the self-signed code-signing certificate "Klavko Release" (10 years) in
#     the login keychain, which keeps the only copy of it;
#  2. stores in the repository's GitHub secrets:
#     MACOS_CERT_P12 + MACOS_CERT_PASSWORD (that certificate) and
#     SPARKLE_ED_KEY (the update signing key from `generate_keys --account klavko`).
# Nothing is written to the repository or left on disk.
set -euo pipefail
cd "$(dirname "$0")/.."
NAME="Klavko Release"
OPENSSL=/usr/bin/openssl   # LibreSSL: Keychain reads its PKCS12 files
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"
SPARKLE=macos/.build/artifacts/sparkle/Sparkle/bin
[[ -x $SPARKLE/generate_keys ]] || { echo "Run 'make app' first (fetches Sparkle)." >&2; exit 1; }

work=$(mktemp -d)
cleanup() { rm -rf "$work"; }
trap cleanup EXIT
pass=$("$OPENSSL" rand -hex 16)

if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  # `security export` cannot pick one identity, and the secret must hold only this one.
  echo "\"$NAME\" is already in the login keychain. Export it from Keychain Access" >&2
  echo "(My Certificates → $NAME → Export) and set MACOS_CERT_P12 by hand." >&2
  exit 1
fi
cat > "$work/openssl.cnf" <<CNF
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
CNF
"$OPENSSL" req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/openssl.cnf" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
"$OPENSSL" pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -name "$NAME" \
  -out "$work/id.p12" -passout "pass:$pass" 2>/dev/null
security import "$work/id.p12" -k "$KEYCHAIN" -P "$pass" -T /usr/bin/codesign >/dev/null
echo "Created \"$NAME\" in the login keychain."

base64 -i "$work/id.p12" | gh secret set MACOS_CERT_P12
printf %s "$pass" | gh secret set MACOS_CERT_PASSWORD
"$SPARKLE/generate_keys" --account klavko -x "$work/ed.key" >/dev/null
gh secret set SPARKLE_ED_KEY < "$work/ed.key"
echo "Secrets set: MACOS_CERT_P12, MACOS_CERT_PASSWORD, SPARKLE_ED_KEY."
