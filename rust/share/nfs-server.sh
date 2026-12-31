#!/usr/bin/bash
#
# Starts (or stops) a throw-away NFS server in a container to test the "nfs:" URLs
# support of agama-transfer.
#
# Usage:
#   nfs-server.sh DIRECTORY    share DIRECTORY (read-only) as the root of the NFS export
#   nfs-server.sh --stop       stop and remove the server
#
# Environment:
#   NFS_IMAGE        container image (default: registry.opensuse.org/opensuse/nfs-server)
#   NFS_CONTAINER    container name (default: agama-nfs-server)
#   CONTAINER_TOOL   podman or docker (default: podman, falling back to docker)
#
# Notes: the image is expected to read its exports from /etc/exports. Check the image
# documentation if it does not. The server uses the kernel NFS server of the host, so the
# container runs privileged and the "nfsd" module must be available.

set -euo pipefail

IMAGE="${NFS_IMAGE:-registry.opensuse.org/opensuse/nfs-server}"
NAME="${NFS_CONTAINER:-agama-nfs-server}"

die() {
  echo "error: $*" >&2
  exit 1
}

if [ -n "${CONTAINER_TOOL:-}" ]; then
  tool="$CONTAINER_TOOL"
elif command -v podman > /dev/null; then
  tool=podman
elif command -v docker > /dev/null; then
  tool=docker
else
  die "podman or docker is required"
fi

# Privileged containers and NFS mounts need root.
run() {
  if [ "$(id -u)" -eq 0 ]; then "$@"; else sudo "$@"; fi
}

usage() {
  sed -n '3,18p' "$0" | sed 's/^# \{0,1\}//'
  exit "${1:-0}"
}

stop_server() {
  run "$tool" rm -f "$NAME" > /dev/null 2>&1 || true
  echo "NFS server '$NAME' removed"
}

case "${1:-}" in
  "" | -h | --help) usage ;;
  --stop)
    stop_server
    exit 0
    ;;
esac

dir="$(realpath -- "$1")"
[ -d "$dir" ] || die "'$dir' is not a directory"

run modprobe nfsd || die "could not load the nfsd kernel module"

stop_server

exports="$(mktemp -d)"
trap 'rm -rf "$exports"' EXIT
# fsid=0 makes the directory the root of the NFSv4 pseudo file system, so a file at
# "$dir/a/b" is reachable as nfs://<host>/a/b.
echo '/nfsshare *(ro,fsid=0,no_subtree_check,insecure,no_root_squash)' > "$exports/exports"
chmod 644 "$exports/exports"

run "$tool" run -d --name "$NAME" --privileged \
  -v "$dir:/nfsshare:Z" \
  -v "$exports/exports:/etc/exports:ro,Z" \
  -p 2049:2049 -p 111:111 -p 111:111/udp \
  "$IMAGE" > /dev/null

sleep 2
if ! run "$tool" ps --filter "name=^${NAME}$" --filter status=running --format '{{.Names}}' |
  grep -qx "$NAME"; then
  run "$tool" logs "$NAME" >&2 || true
  die "the NFS server did not start (see the logs above)"
fi

# Mounting the share needs root.
sudo_prefix=""
if [ "$(id -u)" -ne 0 ]; then
  sudo_prefix="sudo "
fi

cat << MSG
NFS server '$NAME' is running, sharing '$dir'.

Try it (mounting needs root):
  ${sudo_prefix}agama download nfs://127.0.0.1/<path relative to $dir>

Logs: $tool logs $NAME
Stop: $0 --stop
MSG
