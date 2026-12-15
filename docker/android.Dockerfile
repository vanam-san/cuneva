# Android build toolchain for Tauri Vue UI Template.
# Extends the Linux toolchain image (Bun + Rust) with a JDK, the Android SDK/NDK and
# the Rust Android targets. Kept separate so the everyday dev image stays small.
#
# Build with:  ./scripts/docker.ps1 -Android -Build
#   (or: docker compose build dev && docker compose --profile android build android)
ARG BASE_IMAGE=tauri-vue-ui-template-toolchain:local

# ---------------------------------------------------------------------------
# android: everything needed for `bun run tauri android init|build`.
# ---------------------------------------------------------------------------
FROM ${BASE_IMAGE} AS android

RUN apt-get update \
    && apt-get install -y --no-install-recommends unzip \
    && rm -rf /var/lib/apt/lists/*

# Eclipse Temurin JDK 25 (current LTS). Pinned by release and verified by SHA-256.
# Keep the major version in step with JAVA_VERSION in .github/workflows/release.yml.
ARG JDK_RELEASE=25.0.5.1+2
ARG JDK_URL=https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz
ARG JDK_SHA256=760f91b22c3efc9bd1b64ff950598231be82928cc807e30691a0e7a2995a62c0
ENV JAVA_HOME=/opt/jdk
RUN curl -fsSL "${JDK_URL}" -o /tmp/jdk.tar.gz \
    && echo "${JDK_SHA256}  /tmp/jdk.tar.gz" | sha256sum -c - \
    && mkdir -p "${JAVA_HOME}" \
    && tar -xzf /tmp/jdk.tar.gz -C "${JAVA_HOME}" --strip-components=1 \
    && rm /tmp/jdk.tar.gz

# Android SDK command-line tools 24.0, verified by the SHA-1 Google publishes in
# repository2-3.xml.
ARG CMDLINE_TOOLS_BUILD=17093898
ARG CMDLINE_TOOLS_SHA1=004febf4fc1c08a429c3a8bb9811ce5b48c69652
ENV ANDROID_HOME=/opt/android-sdk
ENV ANDROID_SDK_ROOT=${ANDROID_HOME}
RUN curl -fsSL "https://dl.google.com/android/repository/commandlinetools-linux-${CMDLINE_TOOLS_BUILD}_latest.zip" -o /tmp/cmdline-tools.zip \
    && echo "${CMDLINE_TOOLS_SHA1}  /tmp/cmdline-tools.zip" | sha1sum -c - \
    && mkdir -p "${ANDROID_HOME}/cmdline-tools" \
    && unzip -q /tmp/cmdline-tools.zip -d /tmp/cmdline-tools \
    && mv /tmp/cmdline-tools/cmdline-tools "${ANDROID_HOME}/cmdline-tools/latest" \
    && rm -rf /tmp/cmdline-tools /tmp/cmdline-tools.zip

# Android 17 (API 37) platform, build-tools 37.0.0 and NDK r30 (2026 LTS).
ARG ANDROID_PLATFORM=platforms;android-37.0
ARG ANDROID_BUILD_TOOLS=37.0.0
ARG ANDROID_NDK=30.0.16248370
ENV NDK_HOME=${ANDROID_HOME}/ndk/${ANDROID_NDK}
ENV PATH=${JAVA_HOME}/bin:${ANDROID_HOME}/cmdline-tools/latest/bin:${ANDROID_HOME}/platform-tools:${ANDROID_HOME}/build-tools/${ANDROID_BUILD_TOOLS}:${PATH}
RUN yes | sdkmanager --licenses >/dev/null \
    && sdkmanager --install \
        "platform-tools" \
        "${ANDROID_PLATFORM}" \
        "build-tools;${ANDROID_BUILD_TOOLS}" \
        "ndk;${ANDROID_NDK}" \
    && rm -rf "${ANDROID_HOME}/.temp"

# Rust targets: arm64 for release builds, x86_64 for the emulator.
RUN rustup target add aarch64-linux-android x86_64-linux-android

# Gradle's cache lives in a named volume (compose.yaml).
ENV GRADLE_USER_HOME=/root/.gradle

RUN java -version && sdkmanager --version && aapt2 version && ls "${NDK_HOME}/source.properties" \
    && rustup target list --installed

# ---------------------------------------------------------------------------
# android-emulator: adds a headless Android 17 x86_64 emulator (needs /dev/kvm).
# ---------------------------------------------------------------------------
FROM android AS android-emulator

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libpulse0 libgl1 libnss3 libxcomposite1 libxcursor1 libxi6 libxtst6 \
        libxdamage1 libxrandr2 libasound2t64 libdbus-1-3 \
    && rm -rf /var/lib/apt/lists/*

ARG ANDROID_SYSTEM_IMAGE=system-images;android-37.0;google_apis;x86_64
ENV ANDROID_SYSTEM_IMAGE=${ANDROID_SYSTEM_IMAGE}
ENV PATH=${ANDROID_HOME}/emulator:${PATH}
RUN sdkmanager --install "emulator" "${ANDROID_SYSTEM_IMAGE}" \
    && echo no | avdmanager create avd --name phase4 --package "${ANDROID_SYSTEM_IMAGE}" --device pixel_7 \
    && rm -rf "${ANDROID_HOME}/.temp"
