# QEMU and UEFI firmware for `cargo xtask run` and `cargo xtask test` on
# machines without a working QEMU. xtask builds this image on first use.
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install --yes --no-install-recommends qemu-system-x86 ovmf \
    && rm -rf /var/lib/apt/lists/*
