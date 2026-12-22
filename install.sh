#!/bin/sh
set -eu

repo="paulohbmatias/lazypost"
dir="${LAZYPOST_INSTALL_DIR:-$HOME/.local/bin}"
docdir="${LAZYPOST_DOC_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/doc/lazypost}"
version="${LAZYPOST_VERSION:-latest}"

fail() {
    printf 'lazypost install: %s\n' "$1" >&2
    exit 1
}

case "$(uname -s)" in
    Linux) system="unknown-linux-musl" ;;
    Darwin) system="apple-darwin" ;;
    *) fail "no prebuilt binary for $(uname -s); run: cargo install --git https://github.com/$repo" ;;
esac

case "$(uname -m)" in
    x86_64 | amd64) target="x86_64-$system" ;;
    aarch64 | arm64) target="aarch64-$system" ;;
    *) fail "no prebuilt binary for $(uname -m); run: cargo install --git https://github.com/$repo" ;;
esac

if command -v curl >/dev/null 2>&1; then
    fetch() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
    fetch() { wget -qO "$2" "$1"; }
else
    fail "curl or wget is required"
fi

if [ "$version" = "latest" ]; then
    base="https://github.com/$repo/releases/latest/download"
else
    base="https://github.com/$repo/releases/download/$version"
fi

asset="lazypost-$target.tar.gz"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

printf 'Downloading %s\n' "$asset"
fetch "$base/$asset" "$tmp/$asset" || fail "download failed: $base/$asset"
fetch "$base/$asset.sha256" "$tmp/$asset.sha256" || fail "checksum download failed"

expected="$(cut -d ' ' -f 1 "$tmp/$asset.sha256")"
if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$tmp/$asset" | cut -d ' ' -f 1)"
else
    actual="$(shasum -a 256 "$tmp/$asset" | cut -d ' ' -f 1)"
fi
[ "$expected" = "$actual" ] || fail "checksum mismatch for $asset"

tar -xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$dir"
install -m 755 "$tmp/lazypost-$target/lazypost" "$dir/lazypost"

rm -rf "$docdir"
mkdir -p "$docdir"
if [ -d "$tmp/lazypost-$target/docs" ]; then
    cp -R "$tmp/lazypost-$target/README.md" "$tmp/lazypost-$target/docs" "$docdir/"
else
    "$dir/lazypost" docs --write "$docdir" >/dev/null
fi

printf 'Installed %s\n' "$("$dir/lazypost" --version)"
printf 'Binary: %s/lazypost\n' "$dir"
printf 'Guides: %s (or run: lazypost docs)\n' "$docdir"

case ":$PATH:" in
    *":$dir:"*) ;;
    *) printf '\n%s is not on your PATH. Add this to your shell profile:\n  export PATH="%s:$PATH"\n' "$dir" "$dir" ;;
esac
