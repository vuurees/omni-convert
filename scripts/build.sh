#!/usr/bin/env bash
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
action=${1:-build}
blood_bin=${BLOOD_BIN:-blood}
blood_repo=${BLOOD_REPO:-$here/.tools/blood}
wgpu_prefix=${WGPU_NATIVE_PREFIX:-$here/.tools/wgpu-native}
clang_bin=${CLANG_BIN:-clang}
wrapper=$here/.tools/wgpu-clang

die() {
    echo "error: $*" >&2
    exit 1
}

if ! command -v "$blood_bin" >/dev/null 2>&1; then
    die "the Blood compiler is not on PATH. Install Blood 0.0.26 and add it to PATH (or set BLOOD_BIN)."
fi
if ! command -v "$clang_bin" >/dev/null 2>&1; then
    die "clang is not on PATH. Blood's UI package needs Clang 19 or newer (or set CLANG_BIN)."
fi

# Blood 0.0.26 ships the ui toolkit this package links against. The toolkit is
# built from a source checkout because it is not yet an independent package.
if [ ! -f "$blood_repo/workspace.blood" ]; then
    command -v git >/dev/null 2>&1 || die "git is required to fetch the Blood source."
    mkdir -p "$(dirname "$blood_repo")"
    echo "cloning Blood v0.0.26 into $blood_repo"
    git clone --depth 1 --branch v0.0.26 https://github.com/anomalyco/blood.git "$blood_repo"
fi

if [ ! -f "$wgpu_prefix/include/webgpu/webgpu.h" ] || [ ! -f "$wgpu_prefix/lib/libwgpu_native.so" ]; then
    command -v curl >/dev/null 2>&1 || die "curl is required to download wgpu-native."
    command -v unzip >/dev/null 2>&1 || die "unzip is required to unpack wgpu-native."
    case "$(uname -s):$(uname -m)" in
        Linux:x86_64) wgpu_asset=wgpu-linux-x86_64-release.zip ;;
        Linux:aarch64|Linux:arm64) wgpu_asset=wgpu-linux-aarch64-release.zip ;;
        *) die "no wgpu-native download mapping for $(uname -s) $(uname -m); set WGPU_NATIVE_PREFIX to an unpacked wgpu-native v29 tree." ;;
    esac
    mkdir -p "$wgpu_prefix"
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    url="https://github.com/gfx-rs/wgpu-native/releases/download/v29.0.1.1/$wgpu_asset"
    echo "downloading $url"
    curl -fsSL "$url" -o "$tmp/wgpu.zip"
    unzip -q "$tmp/wgpu.zip" -d "$wgpu_prefix"
fi

mkdir -p "$here/.tools"
cat > "$wrapper" <<WRAPPER
#!/bin/sh
prefix="$wgpu_prefix"
clang="$clang_bin"
exec "\$clang" -DUI_LINUX_HAS_WGPU=1 -I"\$prefix/include" -L"\$prefix/lib" -Wl,-rpath,"\$prefix/lib" "\$@"
WRAPPER
chmod +x "$wrapper"

# The app is a workspace member of the Blood checkout, so ui/yaml/toml/csv
# resolve locally instead of being fetched as external packages.
app_dir=$blood_repo/apps/omni
mkdir -p "$app_dir"
rm -f "$app_dir"/*.blood "$app_dir/package.blood" "$app_dir/package.lock"
cp "$here"/*.blood "$app_dir/"

export BLOOD_CC="$wrapper"
cd "$blood_repo"

case "$action" in
    build)
        "$blood_bin" build omni.main -o "$here/omni-convert"
        echo "built $here/omni-convert"
        ;;
    test)
        "$blood_bin" test apps/omni
        ;;
    check)
        "$blood_bin" check apps/omni
        ;;
    *)
        echo "usage: $0 [build|test|check]" >&2
        exit 2
        ;;
esac
