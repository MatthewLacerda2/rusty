#!/usr/bin/env bash
# The shared compile cache's one definition: sccache's pinned release and what a
# build must run with to hit the entries CI's `main` push wrote to the R2 bucket
# (`docs/testing.md`, *The shared compile cache*). The cloud session-start hook and
# the CI composite action `.github/actions/compile-cache` both call it, so the two
# sides cannot drift: an entry is found only when the compiler, the flags and the
# absolute paths cargo passes rustc are the same on the writer and the reader.
#
#   compile_cache.sh install DIR   put the pinned sccache in DIR (a no-op when it is there)
#   compile_cache.sh env           print the KEY=VALUE lines the build runs with
#
# `env` says nothing about the bucket or the keys: the caller owns those, and a
# build without them must run exactly as it does without a cache.
set -euo pipefail

SCCACHE=0.10.0
SCCACHE_SHA256=1fbb35e135660d04a2d5e42b59c7874d39b3deb17de56330b25b713ec59f849b

install_sccache() {
    local dir=$1 tmp
    if "$dir/sccache" --version 2>/dev/null | grep -qF "sccache $SCCACHE"; then
        echo "sccache $SCCACHE"
        return
    fi
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' RETURN
    local name="sccache-v$SCCACHE-x86_64-unknown-linux-musl"
    curl -sSfL --retry 5 --retry-all-errors --retry-delay 5 -o "$tmp/sccache.tgz" \
        "https://github.com/mozilla/sccache/releases/download/v$SCCACHE/$name.tar.gz"
    echo "$SCCACHE_SHA256  $tmp/sccache.tgz" | sha256sum -c - >/dev/null
    tar xzf "$tmp/sccache.tgz" -C "$tmp"
    mkdir -p "$dir"
    install -m 755 "$tmp/$name/sccache" "$dir/sccache"
    echo "sccache $SCCACHE"
}

print_env() {
    # CARGO_HOME: the registry sources' absolute path is part of every dependency's
    # key, so a different one misses every entry. CARGO_INCREMENTAL=0: sccache
    # declines a crate compiled incrementally, so rusty's own unchanged crates come
    # from the cache only with it off. The idle timeout of 0 keeps the server
    # alive between a long build's calls; ignoring its I/O errors makes a server
    # that dies mid-build fall back to compiling, not to failing.
    cat <<'ENV'
CARGO_HOME=/opt/cargo
RUSTC_WRAPPER=sccache
CARGO_INCREMENTAL=0
SCCACHE_REGION=auto
SCCACHE_IDLE_TIMEOUT=0
SCCACHE_IGNORE_SERVER_IO_ERROR=1
ENV
}

case "${1:-}" in
    install) install_sccache "${2:?usage: compile_cache.sh install DIR}" ;;
    env) print_env ;;
    *) echo "usage: compile_cache.sh install DIR | env" >&2; exit 2 ;;
esac
