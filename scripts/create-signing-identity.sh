#!/bin/sh
# Creates "HyperMe Local Signing", a self-signed code-signing identity in your login keychain,
# once. scripts/bundle-macos.sh signs HyperMe.app with it, so macOS keeps Accessibility, Input
# Monitoring and Microphone grants across rebuilds (with an ad-hoc signature every rebuild looks
# like a new app and the grants are lost).
#
# The key and certificate stay in your keychain; nothing is written to the repository. macOS
# asks for your login password once, to trust the certificate for code signing.
#
# If Accessibility ever turns red after a rebuild, macOS stored that grant for one exact build
# (it did on 26 November 2026, before the identity was in use): remove HyperMe from System
# Settings > Privacy & Security > Accessibility with -, then allow it again from HyperMe. The
# new grant names this certificate and survives rebuilds.
#
# The release rehearsal (T-10, scripts/release-rehearsal.sh identity) makes a throwaway one on a
# hosted runner, where no one can answer a password dialog: HYPERME_SIGNING_KEYCHAIN names its
# throwaway keychain, and HYPERME_SIGNING_TRUST=admin trusts the certificate in the machine's admin
# domain with sudo. The second is refused anywhere but a GitHub-hosted runner.
set -eu

name="HyperMe Local Signing"
keychain="${HYPERME_SIGNING_KEYCHAIN:-$HOME/Library/Keychains/login.keychain-db}"
trust="${HYPERME_SIGNING_TRUST:-user}"
case "$trust" in
  user) ;;
  admin)
    root=$(cd "$(dirname "$0")/.." && pwd -P)
    # shellcheck source=rig/probe/guard.sh
    . "$root/rig/probe/guard.sh"
    rig_hosted_guard "scripts/create-signing-identity.sh with HYPERME_SIGNING_TRUST=admin"
    ;;
  *) echo "HYPERME_SIGNING_TRUST is user or admin, not $trust" >&2; exit 2 ;;
esac

if security find-identity -v -p codesigning | grep -q "\"$name\""; then
  echo "\"$name\" already exists and is trusted for code signing."
  exit 0
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat > "$work/req.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $name
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CNF

# macOS's own LibreSSL: its PKCS#12 output is what `security import` reads.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$work/key.pem" -out "$work/cert.pem" -config "$work/req.cnf" 2>/dev/null
# A throwaway password for the transport file only; the file is deleted on exit.
transport=$(/usr/bin/openssl rand -hex 16)
/usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
  -out "$work/identity.p12" -passout "pass:$transport"
security import "$work/identity.p12" -k "$keychain" -P "$transport" -T /usr/bin/codesign
if [ "$trust" = admin ]; then
  sudo security add-trusted-cert -d -r trustRoot -p codeSign -k /Library/Keychains/System.keychain "$work/cert.pem"
else
  echo "Trusting the certificate for code signing: macOS will ask for your login password."
  security add-trusted-cert -r trustRoot -p codeSign -k "$keychain" "$work/cert.pem"
fi

if security find-identity -v -p codesigning | grep -q "\"$name\""; then
  echo "Done: \"$name\" is ready. Now run scripts/bundle-macos.sh."
else
  echo "The identity was imported but is not trusted for code signing yet." >&2
  exit 1
fi
