#!/bin/sh
# Builds the APK: first the Rust core for 64 bit phones, then the app around it.
# Needs ANDROID_HOME, ANDROID_NDK_HOME, the Rust target aarch64-linux-android
# and Gradle 8.13 or newer.
set -eu
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to the NDK folder}"
bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android29-clang"
# 16 KB pages: newer phones need it.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --release --locked -p faderust-android --target aarch64-linux-android
libs=android/app/src/main/jniLibs/arm64-v8a
mkdir -p "$libs"
cp "${CARGO_TARGET_DIR:-target}/aarch64-linux-android/release/libfaderust_android.so" "$libs/"
# The app carries the version of the whole project.
version=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"(.*)".*/\1/')
if [ -n "${ANDROID_KEYSTORE_FILE:-}" ]; then
    kind=release
    gradle -p android assembleRelease -PappVersion="$version"
else
    kind=debug
    gradle -p android assembleDebug -PappVersion="$version"
fi
cp "android/app/build/outputs/apk/$kind/app-$kind.apk" faderust-send-android.apk
