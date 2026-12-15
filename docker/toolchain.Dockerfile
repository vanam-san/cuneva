# Linux build toolchain for Tauri Vue UI Template.
# Bun is the only JavaScript runtime; Rust/Cargo builds the native shell.
FROM oven/bun:1.4.5

ENV DEBIAN_FRONTEND=noninteractive

# Tauri 2 Linux prerequisites (WebKitGTK 4.1, GTK 3, tray, SVG) plus RPM/AppImage tooling.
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

# Headless native smoke test (scripts/smoke-native.ts): a virtual X display,
# a D-Bus session bus, the WebKitGTK WebDriver and tauri-driver.
ARG TAURI_DRIVER_VERSION=2.2.0
RUN apt-get update \
    && apt-get install -y --no-install-recommends xvfb xauth dbus dbus-x11 webkit2gtk-driver \
    && rm -rf /var/lib/apt/lists/* \
    && cargo install tauri-driver --version "${TAURI_DRIVER_VERSION}" --locked \
    && rm -rf "${CARGO_HOME}/registry" "${CARGO_HOME}/git" \
    && tauri-driver --help >/dev/null && which WebKitWebDriver

WORKDIR /app
