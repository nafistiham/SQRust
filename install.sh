#!/usr/bin/env sh
# Installs the sqrust binary.
#
#   SQRUST_VERSION=v0.1.4   install that release instead of the latest
#   INSTALL_DIR=~/.local/bin   install there instead of /usr/local/bin
set -eu

REPO="nafistiham/SQRust"
BIN="sqrust"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
VERSION="${SQRUST_VERSION:-latest}"
RELEASES="https://github.com/${REPO}/releases"

fail() {
  echo "sqrust: $1" >&2
  echo "Other ways to install: https://github.com/${REPO}#install" >&2
  exit 1
}

# The whole script is a function, called on the last line. If the download of
# this script is cut short, nothing runs.
main() {
  target="$(detect_target)"
  archive="${BIN}-${target}.tar.gz"
  if [ "$VERSION" = "latest" ]; then
    url="${RELEASES}/latest/download"
  else
    url="${RELEASES}/download/${VERSION}"
  fi

  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT

  echo "Downloading sqrust (${VERSION}) for ${target}..."
  curl -sSfL "${url}/${archive}" -o "${work}/${archive}" ||
    fail "could not download ${url}/${archive}"
  verify "$url" "$archive" "$work"
  tar -xzf "${work}/${archive}" -C "$work"

  echo "Installing to ${INSTALL_DIR}/${BIN}..."
  # /usr/local/bin doesn't exist on a new Mac.
  as_needed=""
  if ! mkdir -p "$INSTALL_DIR" 2>/dev/null || [ ! -w "$INSTALL_DIR" ]; then
    command -v sudo >/dev/null 2>&1 ||
      fail "cannot write to ${INSTALL_DIR}; set INSTALL_DIR to a folder you own"
    as_needed="sudo"
    sudo mkdir -p "$INSTALL_DIR"
  fi
  # Not `mv`, which would leave the file in /usr/local/bin owned by this user.
  $as_needed install -m 755 "${work}/${BIN}" "${INSTALL_DIR}/${BIN}"

  echo ""
  "${INSTALL_DIR}/${BIN}" --version || fail "the installed binary does not run here"
  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *) echo "Add ${INSTALL_DIR} to your PATH to run it as 'sqrust'." ;;
  esac
}

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os" in
    Linux)
      # The Linux binaries need glibc.
      if ldd --version 2>&1 | grep -qi musl; then
        fail "no binary for musl-based Linux such as Alpine; use cargo install sqrust-cli"
      fi
      case "$arch" in
        x86_64) echo "x86_64-unknown-linux-gnu" ;;
        aarch64 | arm64) echo "aarch64-unknown-linux-gnu" ;;
        *) fail "no binary for Linux on ${arch}" ;;
      esac
      ;;
    Darwin)
      case "$arch" in
        x86_64) echo "x86_64-apple-darwin" ;;
        arm64) echo "aarch64-apple-darwin" ;;
        *) fail "no binary for macOS on ${arch}" ;;
      esac
      ;;
    MINGW* | MSYS* | CYGWIN*)
      fail "on Windows, download sqrust-x86_64-pc-windows-msvc.zip from ${RELEASES}"
      ;;
    *) fail "no binary for ${os}" ;;
  esac
}

# Compare the archive with the checksum published beside it. Releases up to
# v0.1.4 have none, which shows as a 404. Any other failure stops here.
verify() {
  status="$(curl -sSL -w '%{http_code}' "$1/$2.sha256" -o "$3/$2.sha256")" ||
    fail "could not download the checksum of $2; nothing was installed"
  if [ "$status" = "404" ]; then
    echo "This release has no checksum, so the download was not verified."
    return
  fi
  [ "$status" = "200" ] ||
    fail "could not download the checksum of $2 (HTTP ${status}); nothing was installed"
  expected="$(cut -d ' ' -f 1 "$3/$2.sha256")"
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$3/$2" | cut -d ' ' -f 1)"
  else
    actual="$(shasum -a 256 "$3/$2" | cut -d ' ' -f 1)"
  fi
  [ "$expected" = "$actual" ] || fail "checksum mismatch for $2; nothing was installed"
  echo "Checksum verified."
}

main
