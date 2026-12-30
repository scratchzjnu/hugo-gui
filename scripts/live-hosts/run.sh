#!/usr/bin/env bash
# Opt-in live checks for HugoKit RS: real SFTP server, real explicit-TLS FTP server, real
# api.github.com. Everything runs against 127.0.0.1 except the GitHub API call.
#
#   HUGOKIT_LIVE_PYTHON=/path/to/venv/bin/python scripts/live-hosts/run.sh
#
# The Python interpreter needs: paramiko pyftpdlib pyopenssl
#   python3 -m venv /tmp/hugokit-live-venv
#   /tmp/hugokit-live-venv/bin/pip install paramiko pyftpdlib pyopenssl
#
# Runs: real SFTP publish, real FTPS publish (incl. a 53-file batch), a real git push over
# HTTP against an authenticating git-http-backend, the real github.com device-code endpoint
# (placeholder client id -> actionable "unknown Client ID" error), real api.github.com Actions
# run polling, and a real login-Keychain round trip (throwaway account name).
# The device-flow authorization test is skipped here: it needs a registered GitHub OAuth
# App and a human approving the code (run it separately, see tests/live_hosts.rs).
# `real_ssh_push_publishes_a_site_on_github` and `real_token_publish_enables_pages_and_publishes`
# are skipped too: they push real commits to a real repository on github.com and need one
# (HUGOKIT_LIVE_SSH_REPO / HUGOKIT_LIVE_GITHUB_REPO=owner/name; the token test reads the
# signed-in token from the login Keychain). Run them separately, see tests/live_hosts.rs.
#
# Also needs: ssh-keygen, openssl, curl, cargo. The test uses the app's own sftp/curl paths;
# nothing in ~/.ssh is read or written (HUGOKIT_KNOWN_HOSTS points at a temp file).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PY="${HUGOKIT_LIVE_PYTHON:-python3}"
TMP="$(mktemp -d /tmp/hugokit-live.XXXXXX)"
SFTP_PORT="${HUGOKIT_LIVE_SFTP_PORT:-2299}"
FTPS_PORT="${HUGOKIT_LIVE_FTPS_PORT:-2199}"
GIT_PORT="${HUGOKIT_LIVE_GIT_PORT:-2399}"
GIT_TOKEN="gho_livePushToken_42"
SFTP_PID=""
FTPS_PID=""
GIT_PID=""
cleanup() {
  for pid in ${SFTP_PID:-} ${FTPS_PID:-} ${GIT_PID:-}; do
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  rm -rf "$TMP"
}
trap cleanup EXIT

ssh-keygen -q -t ed25519 -f "$TMP/host_key" -N '' -C host
ssh-keygen -q -t ed25519 -f "$TMP/client_key" -N '' -C hugokit-live
openssl req -x509 -newkey rsa:2048 -keyout "$TMP/key.pem" -out "$TMP/cert.pem" -days 2 -nodes \
  -subj "/CN=127.0.0.1" -addext "subjectAltName=IP:127.0.0.1,DNS:localhost" 2>/dev/null
mkdir -p "$TMP/sftp-root/www" "$TMP/ftps-root/www" "$TMP/git-root"
git init --bare -q "$TMP/git-root/repo.git"
git --git-dir "$TMP/git-root/repo.git" config http.receivepack true
: > "$TMP/git-auth.log"

"$PY" "$ROOT/scripts/live-hosts/sftp_server.py" --port "$SFTP_PORT" --root "$TMP/sftp-root" \
  --user "$(id -un)" --host-key "$TMP/host_key" --authorized-keys "$TMP/client_key" \
  >"$TMP/sftp.log" 2>&1 &
SFTP_PID=$!
"$PY" "$ROOT/scripts/live-hosts/ftps_server.py" --port "$FTPS_PORT" --root "$TMP/ftps-root" \
  --user deploy --password s3cret --cert "$TMP/cert.pem" --key "$TMP/key.pem" \
  >"$TMP/ftps.log" 2>&1 &
FTPS_PID=$!
python3 "$ROOT/scripts/live-hosts/git_auth_server.py" --port "$GIT_PORT" --root "$TMP/git-root" \
  --user x-access-token --password "$GIT_TOKEN" --log "$TMP/git-auth.log" \
  >"$TMP/git-server.log" 2>&1 &
GIT_PID=$!

for p in "$SFTP_PORT" "$FTPS_PORT" "$GIT_PORT"; do
  ok=0
  for _ in $(seq 1 60); do
    if nc -z 127.0.0.1 "$p" 2>/dev/null; then ok=1; break; fi
    sleep 0.1
  done
  if [ "$ok" -ne 1 ]; then
    echo "server on port $p did not start"; cat "$TMP/sftp.log" "$TMP/ftps.log" "$TMP/git-server.log" 2>/dev/null; exit 1
  fi
done

cd "$ROOT/src-tauri"
HUGOKIT_KNOWN_HOSTS="$TMP/known_hosts" \
HUGOKIT_LIVE_SFTP_PORT="$SFTP_PORT" HUGOKIT_LIVE_SFTP_USER="$(id -un)" \
HUGOKIT_LIVE_SFTP_KEY="$TMP/client_key" HUGOKIT_LIVE_SFTP_DISK="$TMP/sftp-root" HUGOKIT_LIVE_SFTP_REMOTE=/www \
HUGOKIT_LIVE_FTPS_PORT="$FTPS_PORT" HUGOKIT_LIVE_FTPS_USER=deploy HUGOKIT_LIVE_FTPS_PASS=s3cret \
HUGOKIT_LIVE_FTPS_DISK="$TMP/ftps-root" HUGOKIT_LIVE_FTPS_REMOTE=/www \
HUGOKIT_LIVE_GIT_PORT="$GIT_PORT" HUGOKIT_LIVE_GIT_ROOT="$TMP/git-root" \
HUGOKIT_LIVE_GIT_TOKEN="$GIT_TOKEN" HUGOKIT_LIVE_GIT_LOG="$TMP/git-auth.log" \
CURL_CA_BUNDLE="$TMP/cert.pem" \
cargo test --test live_hosts -- --ignored --nocapture --skip github_device_flow_authorizes_a_real_account --skip real_ssh_push_publishes_a_site_on_github --skip real_token_publish_enables_pages_and_publishes "$@"
