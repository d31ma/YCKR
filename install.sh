#!/bin/sh
set -eu

YCKR_VERSION=""
PIN_MACOS_ARM64=""
PIN_MACOS_X64=""
PIN_LINUX_X64=""
PIN_LINUX_ARM64=""

BASE="https://github.com/d31ma/YCKR/releases/download"
DEST_FLAG=""

fail() {
    echo "yckr installer: $1" >&2
    exit 1
}

usage_failure() {
    echo "yckr installer: $1" >&2
    echo "usage: install.sh [--dir <folder>] [--base-url <url>]" >&2
    exit 2
}

parse_arguments() {
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --dir)
                [ "$#" -ge 2 ] && [ -n "$2" ] || usage_failure "--dir needs a folder"
                DEST_FLAG="$2"
                shift 2
                ;;
            --base-url)
                [ "$#" -ge 2 ] && [ -n "$2" ] || usage_failure "--base-url needs a URL"
                BASE="$2"
                shift 2
                ;;
            *) usage_failure "unknown argument: $1" ;;
        esac
    done
    BASE="${BASE%/}"
}

detect_platform() {
    os=$(uname -s)
    arch=$(uname -m)
    case "$os" in
        Darwin) os_tag="macos" ;;
        Linux) os_tag="linux" ;;
        *) fail "unsupported OS: $os (use install.ps1 on Windows)" ;;
    esac
    case "$arch" in
        x86_64 | amd64) arch_tag="x64" ;;
        arm64 | aarch64) arch_tag="arm64" ;;
        *) fail "unsupported CPU: $arch" ;;
    esac
    platform="${os_tag}-${arch_tag}"
    asset="yckr-${platform}"
}

pinned_checksum() {
    case "$platform" in
        macos-arm64) pinned="$PIN_MACOS_ARM64" ;;
        macos-x64) pinned="$PIN_MACOS_X64" ;;
        linux-x64) pinned="$PIN_LINUX_X64" ;;
        linux-arm64) pinned="$PIN_LINUX_ARM64" ;;
    esac
}

check_release_pins() {
    [ -n "$YCKR_VERSION" ] || fail "this installer has no version pinned, so it is not a release build. Download install.sh from a YCKR release"
    pinned_checksum
    [ -n "$pinned" ] || fail "this installer has no SHA-256 pinned for $platform. Nothing was installed"
    [ "${#pinned}" -eq 64 ] || fail "the SHA-256 pinned for $platform is not 64 characters. Nothing was installed"
    case "$pinned" in
        *[!0-9a-f]*) fail "the SHA-256 pinned for $platform has characters other than lowercase hex digits. Nothing was installed" ;;
    esac
}

choose_install_dir() {
    if [ -n "$DEST_FLAG" ]; then
        dest="$DEST_FLAG"
    elif [ -w /usr/local/bin ]; then
        dest="/usr/local/bin"
    else
        dest="${HOME}/.local/bin"
    fi
    mkdir -p "$dest"
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{ print $1 }'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{ print $1 }'
    else
        fail "no SHA-256 tool found (sha256sum or shasum). Nothing was installed"
    fi
}

download_release() {
    url="${BASE}/v${YCKR_VERSION}/${asset}"
    tmp=$(mktemp "${dest}/.yckr.download.XXXXXX")
    sidecar=$(mktemp)
    trap 'rm -f "$tmp" "$sidecar"' EXIT
    echo "Downloading ${url}"
    curl -fsSL "$url" -o "$tmp" || fail "cannot download ${url}. Check the version and the platform. Nothing was installed"
    curl -fsSL "${url}.sha256" -o "$sidecar" || fail "cannot download ${url}.sha256. Nothing was installed"
}

verify_download() {
    actual=$(sha256_of "$tmp")
    released=$(awk '{ print $1; exit }' "$sidecar")
    [ "$actual" = "$pinned" ] || fail "SHA-256 mismatch with the pinned value for ${asset} (pinned ${pinned}, got ${actual}). Nothing was installed"
    [ "$actual" = "$released" ] || fail "SHA-256 mismatch with the release's ${asset}.sha256 (released ${released}, got ${actual}). Nothing was installed"
}

install_binary() {
    chmod 0755 "$tmp"
    mv "$tmp" "${dest}/yckr"
    echo "Installed yckr ${YCKR_VERSION} to ${dest}/yckr"
}

check_runs() {
    "${dest}/yckr" --version || fail "the installed ${dest}/yckr did not run"
}

print_path_hint() {
    case ":$PATH:" in
        *":${dest}:"*) return 0 ;;
    esac
    echo "Note: ${dest} is not on your PATH. Add it, e.g.:"
    echo "  export PATH=\"${dest}:\$PATH\""
}

main() {
    parse_arguments "$@"
    detect_platform
    check_release_pins
    choose_install_dir
    download_release
    verify_download
    install_binary
    check_runs
    print_path_hint
}

main "$@"
