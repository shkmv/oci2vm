FROM debian:stable-slim

RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      e2fsprogs rsync util-linux coreutils mount kmod bash \
 && rm -rf /var/lib/apt/lists/*

COPY create-ext4.sh /usr/local/bin/create-ext4
RUN chmod +x /usr/local/bin/create-ext4

WORKDIR /
CMD ["bash", "-lc", "echo 'oci2vm-builder ready'; tail -f /dev/null"]

