#!/usr/bin/env bash
# Builds arke.exe for Windows x64 with the build machine's paths remapped, so the exe carries
# `arke/src/...` (and `cargo-registry/...`, `toolchains/...`) instead of the builder's home folder.
#
# Needs Rust (rust-toolchain.toml pins it) and, on Windows, the MSVC Build Tools. On Linux/macOS
# it uses cargo-xwin, which fetches the MSVC headers/libs from Microsoft.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

version="$(tr -d '\r\n' < mkb-version.txt)"
channel="${ARKE_CHANNEL:-stable}"
repo="${ARKE_RELEASES_REPO:-mustafabaker/Arke-MK-B}"
commit="${ARKE_COMMIT:-$(git rev-parse --short=8 HEAD 2>/dev/null || echo '')}"
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
rustup_home="${RUSTUP_HOME:-$HOME/.rustup}"

# Static CRT (the target's rustflags in .cargo/config.toml are ignored when RUSTFLAGS is set),
# then the path remaps.
flags="-C target-feature=+crt-static"
flags="$flags --remap-path-prefix=$root=arke"
flags="$flags --remap-path-prefix=$cargo_home/registry/src=cargo-registry"
flags="$flags --remap-path-prefix=$rustup_home=toolchains"
if [ -n "${GPUI_SHADERS_BYTES_FILE:-}" ]; then
  # Linux cross builds only: a precompiled shaders_bytes.rs, because the Windows-only build
  # script of gpui-pre-windows can't run fxc.exe on Linux.
  export GPUI_SHADERS_BYTES_FILE
fi

export ARKE_VERSION="$version" ARKE_CHANNEL="$channel" ARKE_RELEASES_REPO="$repo" ARKE_COMMIT="$commit"
export RUSTFLAGS="$flags"

echo "Building MK-B $version ($channel, $commit) for x86_64-pc-windows-msvc..."
if [ "$(uname -s)" = "MINGW64_NT" ] || [ "$(uname -s)" = "MSYS_NT" ] || [ "$(uname -s)" = "CYGWIN_NT" ]; then
  cargo build --release --target x86_64-pc-windows-msvc --locked -p arke-app --bin arke
else
  cargo xwin build --release --target x86_64-pc-windows-msvc -p arke-app --bin arke
fi
echo "Built: target/x86_64-pc-windows-msvc/release/arke.exe"
