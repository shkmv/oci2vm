#!/usr/bin/env bash
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "usage: create-ext4 <in_rootfs_dir> <out_image_path> <size_mb>" >&2
  exit 2
fi

IN="$1"
OUT="$2"
SIZE_MB="$3"

if [ ! -d "$IN" ]; then
  echo "input rootfs not found: $IN" >&2
  exit 2
fi

mkdir -p "$(dirname "$OUT")"

echo "[builder] creating sparse image: $OUT (${SIZE_MB}M)"
truncate -s "${SIZE_MB}M" "$OUT"

echo "[builder] mkfs.ext4"
mkfs.ext4 -F -L rootfs "$OUT"

cleanup() {
  set +e
  if mountpoint -q /mntimg; then
    umount /mntimg || true
  fi
  if [ -n "${LOOPDEV:-}" ]; then
    losetup -d "$LOOPDEV" || true
  fi
}
trap cleanup EXIT

mkdir -p /mntimg

echo "[builder] setup loop device"
LOOPDEV=$(losetup -f)
losetup "$LOOPDEV" "$OUT"

echo "[builder] mounting image"
mount -t ext4 "$LOOPDEV" /mntimg

echo "[builder] rsync rootfs"
rsync -aHAX --numeric-ids --delete "$IN"/ /mntimg/

echo "[builder] unmounting"
umount /mntimg
losetup -d "$LOOPDEV"
unset LOOPDEV

echo "[builder] e2fsck and minimize"
e2fsck -f -y "$OUT" || true
resize2fs -M "$OUT"

echo "[builder] done: $OUT"

