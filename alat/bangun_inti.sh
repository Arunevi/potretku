#!/usr/bin/env bash
# Membangun inti Rust untuk Android dan membuat penghubung Kotlin-nya.
# Pakai: alat/bangun_inti.sh <folder hasil> [arm64-v8a x86_64]
# Butuh ANDROID_HOME (dengan NDK terpasang) dan rustup.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
shift
abis=${*:-arm64-v8a}
target=${CARGO_TARGET_DIR:-target}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
ndk=${ANDROID_NDK_HOME:-$(find "$sdk/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -1)}
bin=$(find "$ndk/toolchains/llvm/prebuilt" -mindepth 2 -maxdepth 2 -name bin | head -1)
api=30
mkdir -p "$out/kotlin" "$out/jniLibs"

for abi in $abis; do
  case $abi in
    arm64-v8a) triple=aarch64-linux-android ;;
    x86_64) triple=x86_64-linux-android ;;
    *) echo "ABI tidak dikenal: $abi" >&2; exit 1 ;;
  esac
  rustup target add "$triple" >/dev/null 2>&1 || true
  low=${triple//-/_}
  up=$(echo "$low" | tr a-z A-Z)
  export "CC_$low=$bin/$triple$api-clang" "AR_$low=$bin/llvm-ar" "CARGO_TARGET_${up}_LINKER=$bin/$triple$api-clang"
  # Halaman memori 16 KB, diwajibkan HP Android terbaru.
  export "CARGO_TARGET_${up}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
  cargo build --release --locked -p potretku-core --lib --target "$triple"
  mkdir -p "$out/jniLibs/$abi"
  cp -p "$target/$triple/release/libpotretku_core.so" "$out/jniLibs/$abi/"
done

last=${abis##* }
cargo run -q --locked -p potretku-core --features bindgen --bin uniffi-bindgen -- generate \
  --language kotlin --no-format --out-dir "$out/kotlin" "$out/jniLibs/$last/libpotretku_core.so"
