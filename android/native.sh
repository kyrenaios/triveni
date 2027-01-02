#!/bin/sh
# Builds the bridge to the library for phones and the emulator, its Kotlin side,
# and the bridge for this computer, which the tests use. Needs ANDROID_NDK_ROOT
# and the Rust targets aarch64-linux-android and x86_64-linux-android. With
# “tests”, only what the tests need.
set -e
cd "$(dirname "$0")/bridge"
bin=$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android28-clang
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$bin/x86_64-linux-android28-clang
export CC_aarch64_linux_android=$bin/aarch64-linux-android28-clang
export CC_x86_64_linux_android=$bin/x86_64-linux-android28-clang
export AR_aarch64_linux_android=$bin/llvm-ar AR_x86_64_linux_android=$bin/llvm-ar
app=../app/src
mkdir -p $app/main/jniLibs/arm64-v8a $app/main/jniLibs/x86_64

# Without the symbols of this one the Kotlin side cannot be made
cargo build --locked --features bindgen
cargo run --locked -q --features bindgen --bin uniffi-bindgen -- generate --no-format \
	--library target/debug/libtriveni_android.so --language kotlin --out-dir $app/generated/kotlin
[ "$1" = tests ] && exit

# Pages of 16 KB, which newer phones have, and nothing of where this was built
root=$(cd ../.. && pwd)
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 --remap-path-prefix=$root=triveni --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" \
	cargo build --locked --release --target aarch64-linux-android --target x86_64-linux-android
cp target/aarch64-linux-android/release/libtriveni_android.so $app/main/jniLibs/arm64-v8a/
cp target/x86_64-linux-android/release/libtriveni_android.so $app/main/jniLibs/x86_64/
