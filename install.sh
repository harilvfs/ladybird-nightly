#!/usr/bin/env bash

# usage: curl -fsSL https://raw.githubusercontent.com/harilvfs/ladybird-nightly/main/install.sh | bash
# appimage:  curl -fsSL ... | bash -s -- --appimage
# flatpak:   curl -fsSL ... | bash -s -- --flatpak
# uninstall: curl -fsSL ... | bash -s -- --uninstall

set -euo pipefail

REPO="harilvfs/ladybird-nightly"
DEFAULT_INSTALL_DIR="$HOME/.local/ladybird-nightly"
UNINSTALL=0
FORCE_FLATPAK=0
FORCE_APPIMAGE=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --uninstall)
      UNINSTALL=1
      shift
      ;;
    --flatpak)
      FORCE_FLATPAK=1
      shift
      ;;
    --appimage)
      FORCE_APPIMAGE=1
      shift
      ;;
    --help | -h)
      echo "Usage: install.sh [--flatpak | --appimage] [--uninstall]"
      echo "  --appimage    install the AppImage instead of the package for this distro"
      echo "  --flatpak     install the Flatpak instead of the package for this distro"
      echo "  --uninstall   remove the distro package, the Flatpak and local install files"
      exit 0
      ;;
    *)
      echo "error: unknown argument: $1" >&2
      echo "Run with --help for usage." >&2
      exit 1
      ;;
  esac
done

if [[ "$FORCE_FLATPAK" -eq 1 && "$FORCE_APPIMAGE" -eq 1 ]]; then
  echo "error: --flatpak and --appimage cannot be used together." >&2
  exit 1
fi

if [[ "$UNINSTALL" -eq 1 ]]; then
  echo "Uninstalling Ladybird nightly..."

  if [[ -r /etc/os-release ]]; then
    . /etc/os-release
    DISTRO_ID="${ID:-}"
    DISTRO_ID_LIKE="${ID_LIKE:-}"
    remove_package() {
      if [[ "$(id -u)" -ne 0 ]]; then
        command -v sudo &>/dev/null || {
          echo "error: sudo is required to remove the distro package." >&2
          exit 1
        }
        sudo "$@"
      else
        "$@"
      fi
    }

    if [[ " $DISTRO_ID $DISTRO_ID_LIKE " == *" arch "* ]] && command -v pacman &>/dev/null; then
      if pacman -Qq ladybird-nightly &>/dev/null; then
        remove_package pacman -R --noconfirm ladybird-nightly
      fi
    elif [[ "$DISTRO_ID" == "ubuntu" ]] && command -v dpkg-query &>/dev/null; then
      for package in ladybird-nightly ladybird; do
        if dpkg-query -W -f='${db:Status-Status}' "$package" 2>/dev/null | grep -qx installed; then
          remove_package apt-get remove -y "$package"
          break
        fi
      done
    elif [[ "$DISTRO_ID" == "fedora" ]] && command -v rpm &>/dev/null && command -v dnf &>/dev/null; then
      for package in ladybird-nightly ladybird; do
        if rpm -q --quiet "$package"; then
          remove_package dnf remove -y "$package"
          break
        fi
      done
    elif [[ "$DISTRO_ID" == "opensuse-tumbleweed" ]] && command -v rpm &>/dev/null && command -v zypper &>/dev/null; then
      for package in ladybird-nightly ladybird; do
        if rpm -q --quiet "$package"; then
          remove_package zypper --non-interactive remove "$package"
          break
        fi
      done
    fi
  fi

  # the installer puts the Flatpak in the user installation
  if command -v flatpak &>/dev/null && flatpak info --user org.ladybird.Ladybird &>/dev/null; then
    flatpak uninstall --user --noninteractive -y org.ladybird.Ladybird
  fi

  rm -rf "$DEFAULT_INSTALL_DIR"
  rm -f "$HOME/.local/bin/ladybird" "$HOME/.local/bin/lb"
  rm -f "$HOME/.local/share/applications/ladybird-nightly.desktop"
  rm -f "$HOME/.local/share/icons/hicolor/256x256/apps/ladybird.png"
  rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/ladybird-nightly.svg"
  echo "Removed local install files."
  echo "Done."
  exit 0
fi

command -v curl &>/dev/null || {
  echo "error: curl is required." >&2
  exit 1
}

OS="$(uname -s)"
ARCH="$(uname -m)"
[[ "$OS" == "Linux" ]] || {
  echo "error: only Linux is supported. Got: $OS" >&2
  exit 1
}
[[ "$ARCH" == "x86_64" ]] || {
  echo "error: only x86_64 is supported. Got: $ARCH" >&2
  exit 1
}

DISTRO_ID=""
DISTRO_ID_LIKE=""
DISTRO_VERSION=""
if [[ -r /etc/os-release ]]; then
  . /etc/os-release
  DISTRO_ID="${ID:-}"
  DISTRO_ID_LIKE="${ID_LIKE:-}"
  DISTRO_VERSION="${VERSION_ID:-}"
fi

NATIVE_PREFIX=""
NATIVE_EXT=""
NATIVE_TYPE=""

# asset names are ladybird-nightly-<distro>-x86_64-<date>-<sha>.<ext> as named by the packages workflow
if [[ "$DISTRO_ID" == "ubuntu" && "$DISTRO_VERSION" == "26.04" ]]; then
  NATIVE_PREFIX="ladybird-nightly-ubuntu-26.04-x86_64"
  NATIVE_EXT="deb"
  NATIVE_TYPE="deb"
elif [[ "$DISTRO_ID" == "fedora" && "$DISTRO_VERSION" == "44" ]]; then
  NATIVE_PREFIX="ladybird-nightly-fedora-44-x86_64"
  NATIVE_EXT="rpm"
  NATIVE_TYPE="rpm"
elif [[ "$DISTRO_ID" == "opensuse-tumbleweed" ]]; then
  NATIVE_PREFIX="ladybird-nightly-opensuse-tumbleweed-x86_64"
  NATIVE_EXT="rpm"
  NATIVE_TYPE="zypper"
elif [[ " $DISTRO_ID $DISTRO_ID_LIKE " == *" arch "* ]]; then
  NATIVE_PREFIX="ladybird-nightly-arch-x86_64"
  NATIVE_EXT="pkg.tar.zst"
  NATIVE_TYPE="pacman"
fi

if [[ "$FORCE_FLATPAK" -eq 1 ]]; then
  echo "Installing the Flatpak as requested."
elif [[ "$FORCE_APPIMAGE" -eq 1 ]]; then
  echo "Installing the AppImage as requested."
elif [[ -z "$NATIVE_PREFIX" ]]; then
  echo "No native package for ${DISTRO_ID:-this distro} ${DISTRO_VERSION}, trying the AppImage instead."
else
  echo "Looking for a package built for $DISTRO_ID ${DISTRO_VERSION} ..."
fi

# read the release tags from the public atom feed. unlike api.github.com it has no
# 60-requests-per-hour limit per IP which can causes "403" errors from the API
FEED=$(curl -fsSL "https://github.com/${REPO}/releases.atom") || {
  echo "error: could not fetch the release list from github.com/${REPO}." >&2
  exit 1
}
TAGS=$(echo "$FEED" |
  grep -o 'releases/tag/packages-[0-9]*-[0-9a-f]*' |
  sed 's#releases/tag/##' |
  awk '!seen[$0]++' || true)

[[ -n "$TAGS" ]] || {
  echo "error: no package releases were found." >&2
  echo "The nightly package workflow may not have published one yet." >&2
  exit 1
}

PACKAGE_URL=""
PACKAGE_TYPE=""

# newest first; use the first release that has a package for this distro
if [[ "$FORCE_FLATPAK" -eq 0 && "$FORCE_APPIMAGE" -eq 0 && -n "$NATIVE_PREFIX" ]]; then
  for tag in $TAGS; do
    url="https://github.com/${REPO}/releases/download/${tag}/${NATIVE_PREFIX}-${tag#packages-}.${NATIVE_EXT}"
    # one-byte range request: the signed download links do not accept HEAD requests
    if curl -fsSL -r 0-0 -o /dev/null "$url" 2>/dev/null; then
      PACKAGE_URL="$url"
      PACKAGE_TYPE="$NATIVE_TYPE"
      break
    fi
  done
  if [[ -z "$PACKAGE_URL" ]]; then
    echo "No native package found in recent releases, trying the AppImage."
  fi
fi

# the AppImage is portable and needs no extra runtime so it comes before the Flatpak
if [[ -z "$PACKAGE_URL" && "$FORCE_FLATPAK" -eq 0 ]]; then
  for tag in $TAGS; do
    url="https://github.com/${REPO}/releases/download/${tag}/ladybird-nightly-appimage-x86_64-${tag#packages-}.AppImage"
    if curl -fsSL -r 0-0 -o /dev/null "$url" 2>/dev/null; then
      PACKAGE_URL="$url"
      PACKAGE_TYPE="appimage"
      break
    fi
  done
  if [[ -z "$PACKAGE_URL" && "$FORCE_APPIMAGE" -eq 0 ]]; then
    echo "No AppImage found in recent releases, trying the Flatpak."
  fi
fi

# the Flatpak is the last fallback; it also works on older distros
if [[ -z "$PACKAGE_URL" && "$FORCE_APPIMAGE" -eq 0 ]]; then
  for tag in $TAGS; do
    url="https://github.com/${REPO}/releases/download/${tag}/ladybird-nightly-flatpak-x86_64-${tag#packages-}.flatpak"
    if curl -fsSL -r 0-0 -o /dev/null "$url" 2>/dev/null; then
      PACKAGE_URL="$url"
      PACKAGE_TYPE="flatpak"
      break
    fi
  done
fi

[[ -n "$PACKAGE_URL" ]] || {
  if [[ "$FORCE_FLATPAK" -eq 1 ]]; then
    echo "error: no Flatpak build was found in recent releases." >&2
  elif [[ "$FORCE_APPIMAGE" -eq 1 ]]; then
    echo "error: no AppImage build was found in recent releases." >&2
  else
    echo "error: no Ladybird nightly package was found in recent releases." >&2
  fi
  echo "The build may still be running or may have failed, try again later." >&2
  exit 1
}

if [[ "$PACKAGE_TYPE" == "flatpak" ]]; then
  command -v flatpak &>/dev/null || {
    echo "error: this install needs Flatpak, which is not installed." >&2
    echo "Install it first: https://flatpak.org/setup/" >&2
    exit 1
  }
fi

PACKAGE_TMP=$(mktemp -d)
trap 'rm -rf "$PACKAGE_TMP"' EXIT
PACKAGE_FILE="$PACKAGE_TMP/$(basename "$PACKAGE_URL")"
echo "Downloading: $PACKAGE_URL"
curl -fSL --progress-bar -o "$PACKAGE_FILE" "$PACKAGE_URL"

# the Flatpak and AppImage install to the user directory so only the distro packages need root
SUDO=()
if [[ "$PACKAGE_TYPE" != "flatpak" && "$PACKAGE_TYPE" != "appimage" && "$(id -u)" -ne 0 ]]; then
  command -v sudo &>/dev/null || {
    echo "error: sudo is required to install a distro package." >&2
    exit 1
  }
  SUDO=(sudo)
fi

case "$PACKAGE_TYPE" in
  deb) "${SUDO[@]}" apt-get install -y "$PACKAGE_FILE" ;;
  rpm) "${SUDO[@]}" dnf install -y "$PACKAGE_FILE" ;;
  zypper) "${SUDO[@]}" zypper --non-interactive install --allow-unsigned-rpm "$PACKAGE_FILE" ;;
  pacman) "${SUDO[@]}" pacman -U --noconfirm "$PACKAGE_FILE" ;;
  appimage)
    APPIMAGE_TARGET="$DEFAULT_INSTALL_DIR/ladybird.AppImage"
    mkdir -p "$DEFAULT_INSTALL_DIR" "$HOME/.local/bin" \
      "$HOME/.local/share/applications" \
      "$HOME/.local/share/icons/hicolor/scalable/apps"

    install -m 755 "$PACKAGE_FILE" "$APPIMAGE_TARGET"
    ln -sf "$APPIMAGE_TARGET" "$HOME/.local/bin/ladybird"

    # pull the icon out of the bundle so the menu entry has one
    icon="$HOME/.local/share/icons/hicolor/scalable/apps/ladybird-nightly.svg"
    if (cd "$PACKAGE_TMP" && "$APPIMAGE_TARGET" --appimage-extract 'org.ladybird.Ladybird.svg' >/dev/null 2>&1) &&
      [[ -f "$PACKAGE_TMP/squashfs-root/org.ladybird.Ladybird.svg" ]]; then
      mv "$PACKAGE_TMP/squashfs-root/org.ladybird.Ladybird.svg" "$icon"
    fi

    cat > "$HOME/.local/share/applications/ladybird-nightly.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Ladybird Nightly
Comment=Unofficial Ladybird nightly browser
Exec="$APPIMAGE_TARGET" %U
Icon=ladybird-nightly
Terminal=false
Categories=Network;WebBrowser;
MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;
EOF

    if command -v update-desktop-database &>/dev/null; then
      update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
    fi
    ;;
  flatpak)
    # the bundle needs the KDE runtime from Flathub
    flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
    flatpak install --user --noninteractive -y "$PACKAGE_FILE"
    ;;
esac

if [[ "$PACKAGE_TYPE" == "flatpak" ]]; then
  echo "Ladybird nightly installed as a Flatpak. Run it with: flatpak run org.ladybird.Ladybird"
elif [[ "$PACKAGE_TYPE" == "appimage" ]]; then
  if ! "$APPIMAGE_TARGET" --appimage-version >/dev/null 2>&1; then
    echo "warning: the AppImage could not start. On Debian/Ubuntu install libfuse2, or use --flatpak." >&2
  fi
  case ":$PATH:" in
    *":$HOME/.local/bin:"*)
      echo "Ladybird nightly installed as an AppImage. Run it with: ladybird"
      ;;
    *)
      echo "Ladybird nightly installed as an AppImage. Run it with: $APPIMAGE_TARGET"
      echo "Add $HOME/.local/bin to PATH to use the ladybird command."
      ;;
  esac
else
  echo "Ladybird nightly installed from the distro package. Run it with: ladybird"
fi
