#!/usr/bin/env bash
# Builds the UniFFI native bridge (`graceride-ffi`) and generates Kotlin + Swift bindings.
# Cross-compiles Android .so (via cargo-ndk) and iOS XCFramework when target SDKs are installed.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

RUN_PREFIX=()
if [[ -x "$ROOT/dev-env.sh" ]]; then
  RUN_PREFIX=("$ROOT/dev-env.sh")
fi

run() {
  if [[ ${#RUN_PREFIX[@]} -gt 0 ]]; then
    "${RUN_PREFIX[@]}" "$@"
  else
    "$@"
  fi
}

OUT_BASE="$ROOT/crates/graceride-ffi/bindings"
KOTLIN_OUT="$OUT_BASE/kotlin"
SWIFT_OUT="$OUT_BASE/swift"
mkdir -p "$KOTLIN_OUT" "$SWIFT_OUT"

run cargo build -p graceride-ffi --release --locked

EXT="dylib"
if [[ "$(uname -s)" == "Linux" ]]; then
  EXT="so"
fi
HOST_LIB="$ROOT/target/release/libgraceride_ffi.$EXT"
if [[ ! -f "$HOST_LIB" ]]; then
  echo "Expected cdylib at $HOST_LIB" >&2
  exit 1
fi

run cargo run -p graceride-ffi --bin uniffi-bindgen --locked -- \
  generate --library "$HOST_LIB" --language kotlin --out-dir "$KOTLIN_OUT"
run cargo run -p graceride-ffi --bin uniffi-bindgen --locked -- \
  generate --library "$HOST_LIB" --language swift --out-dir "$SWIFT_OUT"

echo "Generated Kotlin bindings in: $KOTLIN_OUT"
echo "Generated Swift bindings in:  $SWIFT_OUT"

if command -v cargo-ndk >/dev/null 2>&1 && [[ -n "${ANDROID_NDK_HOME:-}" ]]; then
  run cargo ndk -t arm64-v8a -t x86_64 -o "$OUT_BASE/jniLibs" build -p graceride-ffi --release --locked
  echo "Built Android jniLibs in: $OUT_BASE/jniLibs"
else
  echo "Skipping Android .so cross-compile (cargo-ndk / ANDROID_NDK_HOME not configured)"
fi

if [[ "$(uname -s)" == "Darwin" ]]; then
  if ! xcodebuild -version >/dev/null 2>&1 && [[ -d "/Applications/Xcode.app/Contents/Developer" ]]; then
    export DEVELOPER_DIR="/Applications/Xcode.app/Contents/Developer"
  fi
fi

KOTLIN_BRIDGE_SRC="$ROOT/crates/graceride-ffi/kotlin/GraceRideCoreBridge.kt"
if [[ -f "$KOTLIN_BRIDGE_SRC" ]]; then
  cp "$KOTLIN_BRIDGE_SRC" "$KOTLIN_OUT/GraceRideCoreBridge.kt"
fi

if [[ "$(uname -s)" == "Darwin" ]] && command -v xcodebuild >/dev/null 2>&1; then
  INSTALLED_TARGETS="$(run rustup target list --installed)"
  if printf '%s\n' "$INSTALLED_TARGETS" | grep -qx "aarch64-apple-ios" &&
     printf '%s\n' "$INSTALLED_TARGETS" | grep -qx "aarch64-apple-ios-sim" &&
     printf '%s\n' "$INSTALLED_TARGETS" | grep -qx "aarch64-apple-darwin"; then
    run cargo build -p graceride-ffi --release --locked --target aarch64-apple-ios
    run cargo build -p graceride-ffi --release --locked --target aarch64-apple-ios-sim
    run cargo build -p graceride-ffi --release --locked --target aarch64-apple-darwin

    XC_HEADERS="$OUT_BASE/xcframework-headers"
    rm -rf "$XC_HEADERS"
    mkdir -p "$XC_HEADERS"
    cp "$SWIFT_OUT/graceride_ffiFFI.h" "$XC_HEADERS/graceride_ffiFFI.h"
    cp "$SWIFT_OUT/graceride_ffiFFI.modulemap" "$XC_HEADERS/module.modulemap"

    XC_OUT="$ROOT/ios/GraceRideFFI/Frameworks/GraceRideFFI.xcframework"
    rm -rf "$XC_OUT"
    mkdir -p "$(dirname "$XC_OUT")"

    xcodebuild -create-xcframework \
      -library "$ROOT/target/aarch64-apple-ios/release/libgraceride_ffi.a" -headers "$XC_HEADERS" \
      -library "$ROOT/target/aarch64-apple-ios-sim/release/libgraceride_ffi.a" -headers "$XC_HEADERS" \
      -library "$ROOT/target/aarch64-apple-darwin/release/libgraceride_ffi.a" -headers "$XC_HEADERS" \
      -output "$XC_OUT"

    SWIFT_GENERATED_DIR="$ROOT/ios/GraceRideFFI/Sources/GraceRideFFI/Generated"
    mkdir -p "$SWIFT_GENERATED_DIR"
    cp "$SWIFT_OUT/graceride_ffi.swift" "$SWIFT_GENERATED_DIR/graceride_ffi.swift"

    echo "Built 3-slice XCFramework in: $XC_OUT"
    echo "Copied Swift UniFFI bindings to: $SWIFT_GENERATED_DIR/graceride_ffi.swift"
  else
    echo "Skipping iOS XCFramework build (need aarch64-apple-ios, aarch64-apple-ios-sim, and aarch64-apple-darwin targets installed)"
  fi
else
  echo "Skipping iOS XCFramework build (macOS + xcodebuild required)"
fi
