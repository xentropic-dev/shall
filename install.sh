#!/bin/sh
# Installs shall, the tool for executable requirements in Markdown.
#
#     curl -fsSL https://raw.githubusercontent.com/xentropic-dev/shall/main/install.sh | sh
#
# Settings, as environment variables:
#     SHALL_VERSION       a release tag such as v0.1.1 (default: the latest release)
#     SHALL_INSTALL_DIR   where to put the binary (default: ~/.local/bin)
#     SHALL_REPO          the GitHub repository (default: xentropic-dev/shall)

set -eu

# Everything is inside a function that is called on the last line, so a
# download that is cut off part-way runs nothing.
main() {
    repo=${SHALL_REPO:-xentropic-dev/shall}
    version=${SHALL_VERSION:-latest}
    dir=${SHALL_INSTALL_DIR:-$HOME/.local/bin}

    case "$(uname -s)" in
        Linux) os=unknown-linux-musl ;;
        Darwin) os=apple-darwin ;;
        *) fail "shall has no prebuilt binary for $(uname -s). Build it from source: https://github.com/$repo" ;;
    esac
    case "$(uname -m)" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) fail "shall has no prebuilt binary for $(uname -m) processors. Build it from source: https://github.com/$repo" ;;
    esac
    name=shall-$arch-$os
    archive=$name.tar.gz

    if [ -n "${SHALL_BASE_URL:-}" ]; then
        base=$SHALL_BASE_URL
    elif [ "$version" = latest ]; then
        base=https://github.com/$repo/releases/latest/download
    else
        base=https://github.com/$repo/releases/download/$version
    fi

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT

    echo "Downloading $archive ($version)"
    fetch "$base/$archive" "$tmp/$archive"
    fetch "$base/$archive.sha256" "$tmp/$archive.sha256"

    # The checksum guards against a damaged download.
    want=$(cut -d ' ' -f 1 "$tmp/$archive.sha256")
    if command -v sha256sum >/dev/null 2>&1; then
        got=$(sha256sum "$tmp/$archive" | cut -d ' ' -f 1)
    elif command -v shasum >/dev/null 2>&1; then
        got=$(shasum -a 256 "$tmp/$archive" | cut -d ' ' -f 1)
    else
        fail "need sha256sum or shasum to check the download"
    fi
    [ "$want" = "$got" ] || fail "checksum mismatch for $archive: expected $want, got $got"

    tar -xzf "$tmp/$archive" -C "$tmp"
    mkdir -p "$dir"
    # Install under a temporary name and rename, so a running shall is never half-written.
    cp "$tmp/$name/shall" "$dir/.shall.new"
    chmod 755 "$dir/.shall.new"
    mv -f "$dir/.shall.new" "$dir/shall"

    echo "Installed $("$dir/shall" --version) to $dir/shall"
    case ":$PATH:" in
        *":$dir:"*) ;;
        *)
            echo
            echo "$dir is not on your PATH. Add this line to your shell's startup file:"
            echo "    export PATH=\"$dir:\$PATH\""
            ;;
    esac
}

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1" -o "$2" || fail "could not download $1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$1" -O "$2" || fail "could not download $1"
    else
        fail "need curl or wget to download shall"
    fi
}

fail() {
    echo "install.sh: $1" >&2
    exit 1
}

main "$@"
