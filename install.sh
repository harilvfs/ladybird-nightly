#!/usr/bin/env bash

# usage: curl -fsSL https://raw.githubusercontent.com/harilvfs/ladybird-nightly/main/install.sh | bash
# flags: --ubuntu --fedora --opensuse --archlinux --appimage --flatpak --uninstall [--remove-installer]
# bare runs the menu, a method flag installs without confirmation.

set -euo pipefail

REPO="harilvfs/ladybird-nightly"
ASSET="ladybird-nightly-installer-x86_64-unknown-linux-musl"
INSTALLER="ladybird-nightly-installer"
LOCAL_BIN="$HOME/.local/bin"
BASE_URL="https://github.com/${REPO}/releases/download/installer-latest"

die() {
  echo "error: $*" >&2
  exit 1
}

has_terminal() {
  [[ -t 0 ]] || { : < /dev/tty; } 2> /dev/null
}

spin() {
  local pid="$1"
  local msg="$2"
  local frames=(⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏)
  local i=0

  if ! { : > /dev/tty; } 2> /dev/null; then
    wait "$pid"
    return
  fi

  printf '\033[?25l' > /dev/tty
  while kill -0 "$pid" 2> /dev/null; do
    printf '\r%s %s' "${frames[i]}" "$msg" > /dev/tty
    i=$(((i + 1) % ${#frames[@]}))
    sleep 0.08
  done
  printf '\r\033[K\033[?25h' > /dev/tty

  wait "$pid"
}

download() {
  local url="$1"
  local out="$2"
  local msg="$3"

  curl -fsSL --retry 3 --retry-delay 2 -o "$out" "$url" &
  local pid=$!

  spin "$pid" "$msg"
}

install_self() {
  RUNNER="$LOCAL_BIN/$INSTALLER"

  if mkdir -p "$LOCAL_BIN" 2> /dev/null &&
    cp "$TMP_DIR/$ASSET" "$RUNNER" &&
    chmod 0755 "$RUNNER"; then
    return
  fi

  printf 'warning: could not install %s to %s, running from a temporary copy\n' \
    "$INSTALLER" "$LOCAL_BIN" >&2
  RUNNER="$TMP_DIR/$ASSET"
}

on_path() {
  case ":$PATH:" in
  *":$LOCAL_BIN:"*) return 0 ;;
  *) return 1 ;;
  esac
}

ensure_path() {
  local shell config line
  shell="$(basename "${SHELL:-bash}")"

  case "$shell" in
  fish)
    config="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"
    line="fish_add_path \"\$HOME/.local/bin\""
    ;;
  zsh)
    config="${ZDOTDIR:-$HOME}/.zshrc"
    line="export PATH=\"\$HOME/.local/bin:\$PATH\""
    ;;
  bash)
    config="$HOME/.bashrc"
    line="export PATH=\"\$HOME/.local/bin:\$PATH\""
    ;;
  sh)
    config="$HOME/.profile"
    line="export PATH=\"\$HOME/.local/bin:\$PATH\""
    ;;
  *)
    return
    ;;
  esac

  if [[ -f "$config" ]] && grep -qF '.local/bin' "$config"; then
    return
  fi

  mkdir -p "$(dirname "$config")"
  if printf '\n# added by the ladybird nightly installer\n%s\n' "$line" >> "$config" 2> /dev/null; then
    printf 'added %s to PATH in %s\n' "$LOCAL_BIN" "$config" >&2
    printf 'restart your shell to use %s\n' "$INSTALLER" >&2
  fi
}

dispatch() {
  if [[ -t 0 ]]; then
    exec "$RUNNER" "$@"
  elif has_terminal; then
    exec "$RUNNER" "$@" < /dev/tty
  elif [[ " $* " == *" --yes "* || " $* " == *" -y "* ]]; then
    exec "$RUNNER" "$@"
  else
    # no terminal for the menu, use the automatic method
    exec "$RUNNER" --yes "$@"
  fi
}

run_installer() {
  local has_yes=0
  local installs=0

  for arg in "$@"; do
    case "$arg" in
    --yes | -y) has_yes=1 ;;
    --ubuntu | --fedora | --opensuse | --archlinux | --appimage | --flatpak | install)
      installs=1
      ;;
    esac
  done

  # an explicit method is a request to install so keep the old non-interactive behaviour and skip the confirmation prompt
  if [[ "$has_yes" -eq 0 && "$installs" -eq 1 ]]; then
    dispatch --yes "$@"
  else
    dispatch "$@"
  fi
}

[[ "$(uname -s)" == "Linux" ]] || die "only Linux is supported (got $(uname -s))"
[[ "$(uname -m)" == "x86_64" ]] || die "only x86_64 is supported (got $(uname -m))"

command -v curl &> /dev/null || die "curl is required to download the installer"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"; printf "\033[?25h" > /dev/tty 2> /dev/null || true' EXIT

download "$BASE_URL/$ASSET" "$TMP_DIR/$ASSET" "Getting installer..." ||
  die "could not download the installer from $BASE_URL"
download "$BASE_URL/$ASSET.sha256" "$TMP_DIR/$ASSET.sha256" "Getting checksum..." ||
  die "could not download the installer checksum from $BASE_URL"

if command -v sha256sum &> /dev/null; then
  (cd "$TMP_DIR" && sha256sum -c --quiet "$ASSET.sha256") ||
    die "the downloaded installer did not match its checksum"
fi

chmod +x "$TMP_DIR/$ASSET"

install_self
if ! on_path; then
  ensure_path
fi

run_installer "$@"
