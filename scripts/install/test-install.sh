#!/bin/sh
set -u

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
REPO_DIR=$(cd "$SCRIPT_DIR/../.." && pwd)
INSTALL_SH="$REPO_DIR/install.sh"
INSTALL_PS1="$REPO_DIR/install.ps1"
TEST_VERSION="26.12.03.07"
OLD_FORM_VERSION="26.46.02"
ASSETS="yckr-macos-arm64 yckr-macos-x64 yckr-linux-x64 yckr-linux-arm64 yckr-windows-x64.exe yckr-windows-arm64.exe"
PIN_PAIRS="PIN_MACOS_ARM64:yckr-macos-arm64 PIN_MACOS_X64:yckr-macos-x64 PIN_LINUX_X64:yckr-linux-x64 PIN_LINUX_ARM64:yckr-linux-arm64"
PASSED=0
FAILED=0
WORK=""
RELEASE=""
RELEASE_BASE=""

hash_stdin() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum | awk '{ print $1 }'
    else
        shasum -a 256 | awk '{ print $1 }'
    fi
}

hash_file() {
    hash_stdin <"$1"
}

hash_text() {
    printf '%s\n' "$1" | hash_stdin
}

set_assignment() {
    sed "s/^$2=.*\$/$2=\"$3\"/" "$1" >"$1.tmp" && mv "$1.tmp" "$1"
}

new_release() {
    RELEASE="$WORK/release/v$TEST_VERSION"
    RELEASE_BASE="file://$WORK/release"
    mkdir -p "$RELEASE"
    for asset in $ASSETS; do
        printf '#!/bin/sh\necho "yckr fake %s"\n' "$asset" >"$RELEASE/$asset"
        printf '%s  %s\n' "$(hash_file "$RELEASE/$asset")" "$asset" >"$RELEASE/$asset.sha256"
    done
}

make_installer() {
    cp "$INSTALL_SH" "$WORK/install.sh"
    set_assignment "$WORK/install.sh" YCKR_VERSION "$TEST_VERSION"
    for pair in $PIN_PAIRS; do
        pin_name=${pair%%:*}
        pin_asset=${pair#*:}
        set_assignment "$WORK/install.sh" "$pin_name" "$(hash_file "$RELEASE/$pin_asset")"
    done
}

write_uname_shim() {
    # shellcheck disable=SC2016
    printf '%s\n' '#!/bin/sh' 'case "$1" in' '  -s) echo "$FAKE_OS" ;;' '  -m) echo "$FAKE_ARCH" ;;' '  *) /usr/bin/uname "$@" ;;' 'esac' >"$1/uname"
    chmod 0755 "$1/uname"
}

run_installer() {
    script="$1"
    shim="$WORK/shim"
    mkdir -p "$shim" "$WORK/home"
    write_uname_shim "$shim"
    /usr/bin/env -i PATH="$shim:/usr/bin:/bin" HOME="$WORK/home" \
        FAKE_OS="$2" FAKE_ARCH="$3" \
        /bin/sh "$script" --dir "$4" --base-url "$5" >"$WORK/out.log" 2>&1
}

fail_with() {
    echo "  $1"
    sed 's/^/  | /' "$WORK/out.log" 2>/dev/null
    return 1
}

expect_output() {
    grep -qF -- "$1" "$WORK/out.log" || fail_with "output lacks: $1"
}

expect_failure_output() {
    grep -qF -- "$1" "$WORK/out.log" || fail_with "failure message lacks: $1"
}

expect_only_files() {
    [ "$(ls -A "$1" 2>/dev/null)" = "$2" ] || { echo "  $1 holds: $(ls -A "$1" 2>/dev/null)"; return 1; }
}

expect_empty_folder() {
    [ -z "$(ls -A "$1" 2>/dev/null)" ] || { echo "  $1 is not empty: $(ls -A "$1")"; return 1; }
}

test_macos_arm64_installs_into_a_prefix() {
    new_release
    make_installer
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -eq 0 ] || { fail_with "exit code $rc"; return 1; }
    [ -x "$prefix/yckr" ] || { echo "  yckr is not executable"; return 1; }
    grep -qF 'yckr fake yckr-macos-arm64' "$prefix/yckr" || { echo "  wrong file installed"; return 1; }
    expect_only_files "$prefix" "yckr" || return 1
    expect_output "Installed yckr $TEST_VERSION" || return 1
    [ ! -e "$WORK/home/.local/bin/yckr" ] || { echo "  the installer wrote to the home folder"; return 1; }
}

test_an_old_form_version_also_installs() {
    TEST_VERSION="$OLD_FORM_VERSION"
    new_release
    make_installer
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -eq 0 ] || { fail_with "exit code $rc"; return 1; }
    expect_output "Installed yckr $OLD_FORM_VERSION" || return 1
}

test_each_platform_gets_its_own_asset() {
    new_release
    make_installer
    for row in "Darwin arm64 macos-arm64" "Darwin x86_64 macos-x64" "Linux x86_64 linux-x64" "Linux amd64 linux-x64" "Linux aarch64 linux-arm64" "Linux arm64 linux-arm64"; do
        # shellcheck disable=SC2086
        set -- $row
        prefix="$WORK/prefix-$3-$2"
        rc=0
        run_installer "$WORK/install.sh" "$1" "$2" "$prefix" "$RELEASE_BASE" || rc=$?
        [ "$rc" -eq 0 ] || { fail_with "$row: exit code $rc"; return 1; }
        grep -qF "yckr fake yckr-$3" "$prefix/yckr" || { fail_with "$row: wrong asset"; return 1; }
    done
}

test_wrong_pinned_hash_fails_closed() {
    new_release
    make_installer
    set_assignment "$WORK/install.sh" PIN_MACOS_ARM64 "$(hash_text other)"
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer accepted a wrong pin"; return 1; }
    expect_failure_output "mismatch with the pinned value" || return 1
    expect_empty_folder "$prefix" || return 1
}

test_sidecar_that_disagrees_with_the_pin_fails_closed() {
    new_release
    make_installer
    printf '%s  %s\n' "$(hash_text other)" "yckr-macos-arm64" >"$RELEASE/yckr-macos-arm64.sha256"
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer accepted a wrong sidecar"; return 1; }
    expect_failure_output "mismatch with the release's" || return 1
    expect_empty_folder "$prefix" || return 1
}

test_missing_sidecar_fails_closed() {
    new_release
    make_installer
    rm "$RELEASE/yckr-macos-arm64.sha256"
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer accepted a missing sidecar"; return 1; }
    expect_failure_output "cannot download" || return 1
    expect_empty_folder "$prefix" || return 1
}

test_missing_release_asset_fails_closed() {
    new_release
    make_installer
    rm "$RELEASE/yckr-linux-x64" "$RELEASE/yckr-linux-x64.sha256"
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Linux x86_64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer accepted a missing asset"; return 1; }
    expect_failure_output "cannot download" || return 1
    expect_empty_folder "$prefix" || return 1
}

test_unfilled_installer_refuses_to_run() {
    new_release
    prefix="$WORK/prefix"
    rc=0
    run_installer "$INSTALL_SH" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the unfilled installer ran"; return 1; }
    expect_failure_output "not a release build" || return 1
    [ ! -e "$prefix" ] || { echo "  the prefix was created"; return 1; }
}

test_platform_without_a_pin_refuses() {
    new_release
    make_installer
    set_assignment "$WORK/install.sh" PIN_LINUX_ARM64 ""
    prefix="$WORK/prefix"
    rc=0
    run_installer "$WORK/install.sh" Linux aarch64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer ran without a pin"; return 1; }
    expect_failure_output "no SHA-256 pinned for linux-arm64" || return 1
    expect_empty_folder "$prefix" || return 1
}

test_malformed_pins_refuse() {
    new_release
    make_installer
    set_assignment "$WORK/install.sh" PIN_MACOS_ARM64 "abc123"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$WORK/prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  a short pin was accepted"; return 1; }
    expect_failure_output "not 64 characters" || return 1
    upper=$(hash_file "$RELEASE/yckr-macos-arm64" | tr 'a-f' 'A-F')
    set_assignment "$WORK/install.sh" PIN_MACOS_ARM64 "$upper"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$WORK/prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  an upper-case pin was accepted"; return 1; }
    expect_failure_output "lowercase hex digits" || return 1
}

test_unsupported_system_refuses() {
    new_release
    make_installer
    rc=0
    run_installer "$WORK/install.sh" FreeBSD x86_64 "$WORK/prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer ran on FreeBSD"; return 1; }
    expect_failure_output "unsupported OS" || return 1
}

test_unsupported_cpu_refuses() {
    new_release
    make_installer
    rc=0
    run_installer "$WORK/install.sh" Linux riscv64 "$WORK/prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -ne 0 ] || { echo "  the installer ran on riscv64"; return 1; }
    expect_failure_output "unsupported CPU" || return 1
}

test_reinstall_replaces_the_old_binary() {
    new_release
    make_installer
    prefix="$WORK/prefix"
    mkdir -p "$prefix"
    printf 'old\n' >"$prefix/yckr"
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -eq 0 ] || { fail_with "exit code $rc"; return 1; }
    grep -qF 'yckr fake yckr-macos-arm64' "$prefix/yckr" || { echo "  the old binary is still there"; return 1; }
}

test_path_hint_when_prefix_is_not_on_path() {
    new_release
    make_installer
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$WORK/prefix" "$RELEASE_BASE" || rc=$?
    [ "$rc" -eq 0 ] || { fail_with "exit code $rc"; return 1; }
    expect_output "is not on your PATH" || return 1
}

test_base_url_with_a_trailing_slash_works() {
    new_release
    make_installer
    rc=0
    run_installer "$WORK/install.sh" Darwin arm64 "$WORK/prefix" "$RELEASE_BASE/" || rc=$?
    [ "$rc" -eq 0 ] || { fail_with "exit code $rc"; return 1; }
}

run_installer_with_arguments() {
    script="$1"
    shift
    shim="$WORK/shim"
    mkdir -p "$shim" "$WORK/home"
    write_uname_shim "$shim"
    /usr/bin/env -i PATH="$shim:/usr/bin:/bin" HOME="$WORK/home" FAKE_OS=Darwin FAKE_ARCH=arm64 \
        /bin/sh "$script" "$@" >"$WORK/out.log" 2>&1
}

test_an_unknown_argument_is_refused() {
    new_release
    make_installer
    rc=0
    run_installer_with_arguments "$WORK/install.sh" --prefix "$WORK/prefix" || rc=$?
    [ "$rc" -eq 2 ] || { fail_with "exit code $rc"; return 1; }
    expect_failure_output "unknown argument: --prefix" || return 1
    [ ! -e "$WORK/prefix" ] || { echo "  the prefix was created"; return 1; }
}

test_a_flag_without_a_value_is_refused() {
    new_release
    make_installer
    rc=0
    run_installer_with_arguments "$WORK/install.sh" --base-url "$RELEASE_BASE" --dir || rc=$?
    [ "$rc" -eq 2 ] || { fail_with "exit code $rc"; return 1; }
    expect_failure_output "--dir needs a folder" || return 1
}

test_installers_read_no_install_variables() {
    grep -q 'YCKR_INSTALL_' "$INSTALL_SH" "$INSTALL_PS1" && { echo "  an installer still reads a YCKR_INSTALL_ variable"; return 1; }
    return 0
}

test_installers_name_no_other_product() {
    grep -qi 'tachyon' "$INSTALL_SH" "$INSTALL_PS1" && { echo "  an installer names TACHYON"; return 1; }
    grep -qE 'kwyckr|kyckr|byckr' "$INSTALL_SH" "$INSTALL_PS1" && { echo "  an installer names an engine"; return 1; }
    return 0
}

test_posix_installer_passes_shellcheck() {
    command -v shellcheck >/dev/null 2>&1 || { echo "  shellcheck is not installed"; return 1; }
    shellcheck "$INSTALL_SH" "$SCRIPT_DIR/test-install.sh"
}

test_windows_installer_checks_by_reading() {
    # shellcheck disable=SC2016
    for text in '$PinWindowsX64' '$PinWindowsArm64' 'Get-FileHash' 'Get-YckrReleasePin' 'user PATH' 'SHA-256 mismatch' 'yckr-$platform.exe' '[string]$Dir' '[string]$BaseUrl'; do
        grep -qF -- "$text" "$INSTALL_PS1" || { echo "  install.ps1 lacks: $text"; return 1; }
    done
}

run_test() {
    test_name="$1"
    WORK=$(mktemp -d)
    if "$test_name" >"$WORK/test.log" 2>&1; then
        echo "PASS $test_name"
        PASSED=$((PASSED + 1))
    else
        echo "FAIL $test_name"
        sed 's/^/    /' "$WORK/test.log"
        FAILED=$((FAILED + 1))
    fi
    rm -rf "$WORK"
}

ALL_TESTS="
test_macos_arm64_installs_into_a_prefix
test_an_old_form_version_also_installs
test_each_platform_gets_its_own_asset
test_wrong_pinned_hash_fails_closed
test_sidecar_that_disagrees_with_the_pin_fails_closed
test_missing_sidecar_fails_closed
test_missing_release_asset_fails_closed
test_unfilled_installer_refuses_to_run
test_platform_without_a_pin_refuses
test_malformed_pins_refuse
test_unsupported_system_refuses
test_unsupported_cpu_refuses
test_reinstall_replaces_the_old_binary
test_path_hint_when_prefix_is_not_on_path
test_base_url_with_a_trailing_slash_works
test_an_unknown_argument_is_refused
test_a_flag_without_a_value_is_refused
test_installers_read_no_install_variables
test_installers_name_no_other_product
test_posix_installer_passes_shellcheck
test_windows_installer_checks_by_reading
"

for test_case in $ALL_TESTS; do
    run_test "$test_case"
done

echo "installer tests: $PASSED passed, $FAILED failed"
[ "$FAILED" -eq 0 ]
