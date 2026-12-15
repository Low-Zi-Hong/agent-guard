#!/bin/sh
# Install the latest agent-guard release on Linux or macOS.
set -eu

REPO="Low-Zi-Hong/agent-guard"
BIN_NAME="agent-guard"
OS="$(uname -s)"
ARCH="$(uname -m)"

fail() {
    printf 'agent-guard installer: %s\n' "$1" >&2
    exit 1
}

case "$OS" in
    Linux)
        case "$ARCH" in
            x86_64 | amd64)
                ASSET="agent-guard-linux-x86_64"
                ;;
            *)
                fail "unsupported Linux architecture '$ARCH'; only x86_64 binaries are published. Build from source with: cargo install --git https://github.com/$REPO"
                ;;
        esac
        ;;
    Darwin)
        case "$ARCH" in
            arm64 | aarch64)
                ASSET="agent-guard-macos-aarch64"
                ;;
            x86_64)
                ASSET="agent-guard-macos-x86_64"
                ;;
            *)
                fail "unsupported macOS architecture '$ARCH'."
                ;;
        esac
        ;;
    *)
        fail "unsupported operating system '$OS'; use install.ps1 on Windows."
        ;;
esac

TMP_DIR="$(mktemp -d 2>/dev/null || mktemp -d -t agent-guard.XXXXXX)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup 0
trap 'exit 1' 1 2 3 15

TMP_BIN="$TMP_DIR/$BIN_NAME"
URL="https://github.com/$REPO/releases/latest/download/$ASSET"

printf 'Downloading %s...\n' "$ASSET"
if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 --connect-timeout 15 "$URL" -o "$TMP_BIN" || fail "failed to download $URL"
elif command -v wget >/dev/null 2>&1; then
    wget -qO "$TMP_BIN" "$URL" || fail "failed to download $URL"
else
    fail "curl or wget is required to download agent-guard."
fi

chmod +x "$TMP_BIN"
if ! "$TMP_BIN" --version >/dev/null 2>&1; then
    fail "the downloaded binary could not run on this system."
fi

if [ -d /usr/local/bin ] && [ -w /usr/local/bin ]; then
    INSTALL_DIR="/usr/local/bin"
else
    [ -n "${HOME:-}" ] || fail "HOME is not set and /usr/local/bin is not writable."
    INSTALL_DIR="$HOME/.local/bin"
fi

mkdir -p "$INSTALL_DIR" || fail "cannot create $INSTALL_DIR."
TARGET="$INSTALL_DIR/$BIN_NAME"

if ! cp "$TMP_BIN" "$TARGET"; then
    fail "cannot write $TARGET. Re-run with sudo or make $INSTALL_DIR writable."
fi
chmod +x "$TARGET"

print_path_help() {
    printf '\n'
    printf 'Installed %s\n' "$TARGET"
    printf '\n'
    if [ "$INSTALL_DIR" = "${HOME:-}/.local/bin" ]; then
        printf '%s is not in your PATH. Add it by appending this line to your shell profile\n' "$INSTALL_DIR"
        printf '(~/.bashrc, ~/.zshrc, or ~/.profile):\n'
        printf '\n'
        printf '  export PATH="$HOME/.local/bin:$PATH"\n'
    else
        printf '%s is not in your PATH. Add it to your shell profile, for example:\n' "$INSTALL_DIR"
        printf '\n'
        printf '  export PATH="%s:$PATH"\n' "$INSTALL_DIR"
    fi
    printf '\n'
    printf 'Then restart your terminal and run: agent-guard --version\n'
}

case ":${PATH:-}:" in
    *":$INSTALL_DIR:"*)
        printf 'Installed %s\n' "$TARGET"
        ;;
    *)
        print_path_help
        ;;
esac
