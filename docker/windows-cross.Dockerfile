# Windows x64 cross-compile toolchain for Cuneva: builds the NSIS installer from Linux.
# Extends the Linux toolchain image (Bun + Rust). Build with: ./scripts/docker.ps1 -Windows -Build
# Build the installer: ./scripts/docker.ps1 -Windows bun run tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
# WiX (MSI) does not run on Linux, so only the NSIS setup.exe is produced.
ARG BASE_IMAGE=cuneva-toolchain:local
FROM ${BASE_IMAGE} AS windows-cross

RUN apt-get update \
    && apt-get install -y --no-install-recommends nsis lld llvm clang \
    && rm -rf /var/lib/apt/lists/* \
    && makensis -VERSION && clang --version | head -1

ARG CARGO_XWIN_VERSION=0.19.2
RUN rustup target add x86_64-pc-windows-msvc \
    && cargo install cargo-xwin --version "${CARGO_XWIN_VERSION}" --locked \
    && rm -rf "${CARGO_HOME}/registry" "${CARGO_HOME}/git" \
    && cargo xwin --version

# cargo-xwin downloads the MSVC CRT and Windows SDK here on first use
# (Microsoft's license applies); keep it in a volume.
ENV XWIN_CACHE_DIR=/root/.cache/cargo-xwin
