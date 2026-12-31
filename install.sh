#!/bin/sh
# Install cctabs from GitHub Releases:
#   curl -fsSL https://raw.githubusercontent.com/code4mk/claude-code-tabs/main/install.sh | sh
#
# CCTABS_INSTALL_DIR  where to put it (default: ~/.local/bin)
# CCTABS_VERSION      which version, such as 0.1.0 (default: the latest)
set -eu

repo="https://github.com/code4mk/claude-code-tabs"

fail() {
  echo "cctabs install: $*" >&2
  exit 1
}

fetch() {
  curl -fsSL --proto '=https' --retry 2 --connect-timeout 15 "$@"
}

# Everything is in a function, so a download cut off halfway runs nothing.
main() {
  [ "$(uname -s)" = Darwin ] || fail "only macOS is supported"
  # Under Rosetta, uname reports x86_64 on an Apple Silicon Mac.
  if [ "$(uname -m)" = arm64 ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then
    target=aarch64-apple-darwin
  else
    target=x86_64-apple-darwin
  fi

  version="${CCTABS_VERSION:-}"
  if [ -z "$version" ]; then
    # The "latest" page redirects to .../releases/tag/v<version>.
    latest="$(fetch -o /dev/null -w '%{url_effective}' "$repo/releases/latest")" ||
      fail "could not find the latest release"
    version="${latest##*/}"
  fi
  version="${version#v}"
  case "$version" in
    [0-9]*) ;;
    *) fail "could not find the latest release" ;;
  esac

  dir="${CCTABS_INSTALL_DIR:-$HOME/.local/bin}"
  file="cctabs-$version-$target.tar.gz"
  tmp="$(mktemp -d)"
  new=""
  trap 'rm -rf "$tmp"; [ -z "$new" ] || rm -f "$new"' EXIT
  trap 'exit 1' HUP INT TERM

  echo "Downloading cctabs $version ($target)"
  fetch -o "$tmp/$file" "$repo/releases/download/v$version/$file" ||
    fail "could not download $file"
  fetch -o "$tmp/SHA256SUMS" "$repo/releases/download/v$version/SHA256SUMS" ||
    fail "could not download the checksums"

  want="$(awk -v f="$file" '$2 == f { print $1 }' "$tmp/SHA256SUMS")"
  got="$(shasum -a 256 "$tmp/$file" | cut -d ' ' -f 1)"
  if [ -z "$want" ] || [ "$want" != "$got" ]; then
    fail "the checksum doesn't match, so nothing was installed"
  fi

  tar -xzf "$tmp/$file" -C "$tmp" cctabs
  mkdir -p "$dir"
  # Copy next to the old version, then rename, so it is replaced in one step.
  new="$dir/.cctabs.$$"
  cp "$tmp/cctabs" "$new"
  chmod 755 "$new"
  mv -f "$new" "$dir/cctabs"
  echo "Installed $dir/cctabs"

  found="$(command -v cctabs || true)"
  echo
  if [ "$found" = "$dir/cctabs" ]; then
    echo "To finish, run this and then open a new tab:"
    echo "  cctabs setup"
    return
  fi
  if [ -n "$found" ]; then
    echo "Note: another cctabs comes first on your PATH: $found"
  fi
  case "${SHELL:-}" in
    */bash) rc=.bash_profile
      for f in .profile .bash_login .bash_profile; do
        [ ! -e "$HOME/$f" ] || rc="$f"
      done
      rc="$HOME/$rc" ;;
    *) rc="${ZDOTDIR:-$HOME}/.zshrc" ;;
  esac
  echo "To finish, run these and then open a new tab:"
  echo "  echo 'export PATH=\"$dir:\$PATH\"' >> \"$rc\""
  echo "  \"$dir/cctabs\" setup"
}

main
