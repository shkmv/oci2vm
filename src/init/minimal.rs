use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

use crate::oci::manifest::ContainerConfig;

pub fn write_minimal_init(root: &Path) -> Result<()> {
    let sbin = root.join("sbin");
    let init_path = sbin.join("init");
    if !sbin.exists() {
        fs::create_dir_all(&sbin).context("create /sbin")?;
    }
    // Remove existing init (busybox init doesn't work well for containers)
    if fs::symlink_metadata(&init_path).is_ok() {
        fs::remove_file(&init_path).context("remove existing init")?;
    }
    let script = MINIMAL_INIT;
    fs::write(&init_path, script).context("write /sbin/init")?;
    // chmod +x
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&init_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&init_path, perms)?;
    }
    Ok(())
}

pub fn write_container_json(root: &Path, cfg: &ContainerConfig) -> Result<()> {
    let data = serde_json::json!({
        "entrypoint": cfg.entrypoint.clone().unwrap_or_default(),
        "cmd": cfg.cmd.clone().unwrap_or_default(),
        "env": cfg.env.clone().unwrap_or_default(),
        "workdir": cfg.working_dir.clone().unwrap_or_default(),
    });
    fs::write(
        root.join(".container.json"),
        serde_json::to_vec_pretty(&data)?,
    )
    .context("write /.container.json")?;
    Ok(())
}

const MINIMAL_INIT: &str = r#"#!/bin/sh
set -eu

echo "[init] starting minimal init"

mkdir -p /proc /sys /dev /run /tmp /dev/pts /dev/shm || true
mount -t proc proc /proc || true
mount -t sysfs sysfs /sys || true
mount -t devtmpfs devtmpfs /dev || true
mount -t devpts devpts /dev/pts || true
mount -t tmpfs tmpfs /run || true
mount -t tmpfs -o mode=1777 tmpfs /dev/shm || true

ip link set lo up 2>/dev/null || true
ip link set eth0 up 2>/dev/null || true
(udhcpc -i eth0 -q || dhclient eth0 || dhcpcd eth0) &

child_pid=0

term_handler() {
  if [ "$child_pid" -ne 0 ]; then
    kill -TERM "$child_pid" 2>/dev/null || true
  fi
}

trap term_handler TERM INT

reap() {
  while true; do
    wait -n || break
  done
}

trap reap CHLD

ENTRYPOINT_CMD="/bin/sh"
ARGS=""
if [ -f /.container.json ]; then
  # shellcheck disable=SC2155
  JSON=$(cat /.container.json)
  EP=$(echo "$JSON" | sed -n 's/.*"entrypoint": \[\([^\]]*\)\].*/\1/p')
  CM=$(echo "$JSON" | sed -n 's/.*"cmd": \[\([^\]]*\)\].*/\1/p')
  WD=$(echo "$JSON" | sed -n 's/.*"workdir": "\([^"]*\)".*/\1/p')
  if [ -n "$WD" ]; then cd "$WD" || true; fi
  # naive parser: take first word from entrypoint/cmd if present
  EP_WORD=$(echo "$EP" | awk -F',' '{print $1}' | tr -d ' "')
  CM_WORDS=$(echo "$CM" | tr -d '"')
  if [ -n "$EP_WORD" ]; then ENTRYPOINT_CMD="$EP_WORD"; fi
  if [ -n "$CM_WORDS" ]; then ARGS="$CM_WORDS"; fi
fi

if [ ! -x "$ENTRYPOINT_CMD" ]; then
  echo "[init] entrypoint not executable, falling back to /bin/sh"
  ENTRYPOINT_CMD="/bin/sh"
fi

echo "[init] exec: $ENTRYPOINT_CMD $ARGS"
setsid sh -c "$ENTRYPOINT_CMD $ARGS" &
child_pid=$!
wait "$child_pid"
exit 0
"#;
