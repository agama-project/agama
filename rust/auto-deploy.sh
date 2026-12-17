#!/bin/bash
# Watch the Agama Rust source code and automatically rebuild + redeploy the
# binaries to a testing VM whenever a source file changes.
#
# Usage:
#   ./auto-deploy.sh [debug|release]
#
# Environment variables:
#   AGAMA_SERVER - target host to deploy to (default: "agama.local")
#
# Always connects as the "root" user, and requires passwordless SSH access
# (e.g. via an SSH key) to the target host.
#
# Requires "inotifywait" (from the "inotify-tools" package) to watch for
# source changes.

set -uo pipefail

if [ -t 1 ]; then
  COLOR_RED='\033[31m'
  COLOR_GREEN='\033[32m'
  COLOR_RESET='\033[0m'
else
  COLOR_RED=''
  COLOR_GREEN=''
  COLOR_RESET=''
fi

log() {
  echo "[$(date '+%H:%M:%S')] $*"
}

log_error() {
  echo -e "[$(date '+%H:%M:%S')] ${COLOR_RED}$*${COLOR_RESET}" >&2
}

log_success() {
  echo -e "[$(date '+%H:%M:%S')] ${COLOR_GREEN}$*${COLOR_RESET}"
}

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

if ! command -v inotifywait >/dev/null 2>&1; then
  log_error "Error: 'inotifywait' not found, install the 'inotify-tools' package."
  exit 1
fi

: "${AGAMA_SERVER:=agama.local}"
REMOTE="root@${AGAMA_SERVER}"

PROFILE="${1:-debug}"
case "$PROFILE" in
  debug)
    CARGO_PROFILE_FLAGS=()
    ;;
  release)
    CARGO_PROFILE_FLAGS=(--release)
    ;;
  *)
    log_error "Usage: $0 [debug|release]"
    exit 1
    ;;
esac

# packages producing the binaries which are actually deployed, see install.sh
PACKAGES=(agama-cli agama-autoinstall agama-proxy agama-server)
BINARIES=(agama agama-autoinstall agama-proxy-setup agama-web-server)
TARGET_DIR="target/${PROFILE}"

# rebuild the binaries and redeploy them to the testing VM
deploy() {
  log "Building (${PROFILE})..."

  local cargo_args=(build "${CARGO_PROFILE_FLAGS[@]}")
  for pkg in "${PACKAGES[@]}"; do
    cargo_args+=(-p "$pkg")
  done

  if ! cargo "${cargo_args[@]}"; then
    log_error "Build failed, not deploying."
    return 1
  fi

  local files=()
  for bin in "${BINARIES[@]}"; do
    files+=("${TARGET_DIR}/${bin}")
  done

  log "Stopping agama-web-server.service on ${AGAMA_SERVER}..."
  if ! ssh "$REMOTE" "systemctl stop agama-web-server.service"; then
    log_error "Failed to stop the service on ${AGAMA_SERVER}, not deploying."
    return 1
  fi

  log "Copying binaries to ${AGAMA_SERVER}:/usr/bin..."
  if ! scp "${files[@]}" "${REMOTE}:/usr/bin/"; then
    log_error "Failed to copy the binaries to ${AGAMA_SERVER}."
    return 1
  fi

  log "Restarting services on ${AGAMA_SERVER}..."
  # restart also Firefox to reload the new access token
  if ! ssh "$REMOTE" "systemctl restart agama.service agama-web-server.service && killall firefox"; then
    log_error "Failed to restart the services on ${AGAMA_SERVER}."
    return 1
  fi

  log_success "Deployed successfully."
}

log "Watching for Rust source changes in ${SCRIPT_DIR}, deploying to ${REMOTE}..."
deploy

# exclude the build output and VCS/editor noise
EXCLUDE_RE='/target/|/\.git/|~$|\.sw[a-z]$'

while true; do
  inotifywait -r -e modify,create,delete,move --exclude "$EXCLUDE_RE" -q . >/dev/null
  # debounce: keep draining events for 1s of silence before rebuilding,
  # so that e.g. a multi-file save only triggers a single rebuild
  while inotifywait -r -e modify,create,delete,move --exclude "$EXCLUDE_RE" -q -t 1 . >/dev/null 2>&1; do
    :
  done
  deploy
done
