# Linux build toolchain for Cuneva.
# Bun is the only JavaScript runtime; Rust/Cargo builds the native shell.
FROM oven/bun:1.4.5

ENV DEBIAN_FRONTEND=noninteractive

# Tauri 2 Linux prerequisites (WebKitGTK 4.1, GTK 3, SVG), needed to compile and test the Rust
# crate on Linux. appindicator and rpm are left over from the desktop builds (removed in Phase 8);
# they stay so this layer and the Android images built on it are not rebuilt.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates curl wget file git pkg-config xdg-utils \
        libssl-dev libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
        libayatana-appindicator3-dev libxdo-dev rpm \
    && rm -rf /var/lib/apt/lists/*

ARG RUST_TOOLCHAIN=1.100.1
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    APPIMAGE_EXTRACT_AND_RUN=1

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --no-modify-path --profile minimal \
            --default-toolchain "${RUST_TOOLCHAIN}" --component rustfmt,clippy \
    && rustc --version && cargo --version && bun --version

WORKDIR /app
