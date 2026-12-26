#!/bin/sh
set -eu
umask 022
unset CDPATH TAR_OPTIONS GZIP
export LC_ALL=C

fail() { echo "$*" >&2; exit 1; }
[ "$#" -eq 0 ] || fail 'Usage: ./packaging/release.sh'
[ ! -L "$0" ] || fail 'Run the release script directly, not via a symlink.'
cd "$(dirname "$0")/.."

target=x86_64-unknown-linux-musl
out=target/dist
common='.env README.md INSTALL.md LICENSE THIRD-PARTY-NOTICES.txt
screenshots/home-en.png screenshots/terminal-en.png
screenshots/home-zh-TW.png screenshots/terminal-zh-TW.png'
sources='Cargo.toml Cargo.lock .gitignore
src/access.rs src/agent.rs src/config.rs src/launch.rs src/main.rs src/native.rs src/pty.rs src/tmux.rs src/upload.rs
web/app.css web/app.js web/index.html web/terminal.js web/attachments.css web/attachments.js
packaging/README.md packaging/notices.py packaging/nomi-terminal.service'

for dir in src web packaging screenshots target "$out"; do
    [ ! -L "$dir" ] || fail "Refusing symlink: $dir"
done
for file in $common $sources serve.sh packaging/release.sh; do
    [ ! -L "$file" ] && [ -f "$file" ] || fail "Expected a regular file: $file"
done
version=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml)
case "$version" in ''|*[!0-9A-Za-z.+-]*) fail 'Invalid package version';; esac
binary=nomi-$version-linux-x86_64
source=nomi-$version-source
for name in "$binary" "$source"; do
    for file in "$name.tar.gz" "$name.tar.gz.sha256"; do
        [ ! -L "$out/$file" ] || fail "Refusing symlink: $out/$file"
    done
done
mkdir -p "$out"
work=$(mktemp -d "$out/.package.XXXXXX")
trap 'rm -rf "$work"' EXIT
stage=$work/$source
mkdir -m 755 "$stage" "$stage/src" "$stage/web" "$stage/packaging" "$work/$binary" "$stage/screenshots"
for file in $common $sources; do
    install -m 644 "$file" "$stage/$file"
done
install -m 755 serve.sh "$stage/"
install -m 755 packaging/release.sh "$stage/packaging/"

# Even a commented-out setting can identify a private installation.
template=f7ec10c74d7f027948f0c050168e1026252634acd9f0f8f4ac23b8b714faa308
awk '!/^[[:space:]]*(#|$)/ { exit 1 }' "$stage/.env" &&
    printf '%s  %s\n' "$template" "$stage/.env" | sha256sum --check --status ||
    fail 'Release requires the reviewed, comment-only .env template.'

# Reject accidental replacement with a live terminal screenshot.
(
    cd "$stage"
    sha256sum --check --status <<'IMAGES'
ce1217e9bc9caff7b8df5904719af57d1311a8e2a6b44e90cf151c46bfb94977  screenshots/home-en.png
46d0243881ee24df631410567cbdde3b60d564762c71c551841d62d18156b6f8  screenshots/terminal-en.png
e273175757c3ac6f1b090bd8c0fd1b3cff26b646f8f1f3fa46caeba21b3f85d7  screenshots/home-zh-TW.png
cd9463a1248d319afd25dd226f270d8f2d9ccd52df8ebb391a9697f063cdf137  screenshots/terminal-zh-TW.png
IMAGES
) || fail 'Review screenshot content and metadata before updating image hashes.'

if [ -z "${CARGO_HOME:-}" ] && [ -d target/cargo-home ]; then
    export CARGO_HOME="$PWD/target/cargo-home"
elif [ -n "${CARGO_HOME:-}" ]; then
    CARGO_HOME=$(realpath -e "$CARGO_HOME")
    export CARGO_HOME
fi

archive() (
    cd "$work"
    tar --format=ustar --numeric-owner --owner=0 --group=0 --mtime=@0 --sort=name -cf "$1.tar" "$1"
    gzip -n "$1.tar"
    sha256sum "$1.tar.gz" > "$1.tar.gz.sha256"
)

# Build only the files in the source archive. Never reuse a workspace executable.
(
    cd "$stage"
    python3 -I packaging/notices.py > ../notices.txt
    cmp -s THIRD-PARTY-NOTICES.txt ../notices.txt ||
        fail 'Review and regenerate THIRD-PARTY-NOTICES.txt with python3 packaging/notices.py.'
)
archive "$source"
(
    cd "$stage"
    cargo +stable build --frozen --release --target "$target" --target-dir ../build
    for file in $common; do
        install -D -m 644 "$file" "../$binary/$file"
    done
    install -m 755 serve.sh "../$binary/"
)
exe=$work/build/$target/release/nomi
[ ! -L "$exe" ] && [ -f "$exe" ] || fail 'Expected a regular Nomi TerMan executable.'
install -m 755 "$exe" "$work/$binary/"
archive "$binary"

for name in "$binary" "$source"; do
    for file in "$name.tar.gz" "$name.tar.gz.sha256"; do
        mv -fT "$work/$file" "$out/$file"
        printf '%s\n' "$out/$file"
    done
done
