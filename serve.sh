#!/bin/sh
set -eu
base=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
bin=${NOMI_BIN:-"$base/nomi"}
if [ ! -x "$bin" ] && [ -z "${NOMI_BIN:-}" ]; then
    bin=$base/target/release/nomi
fi
for arg do
    case "$arg" in
        --config) exec "$bin" "$@" ;;
        --) break ;;
    esac
done
for config in "$base/.env.local" "$base/.env"; do
    if [ -e "$config" ] || [ -L "$config" ]; then
        set -- --config "$config" "$@"
        break
    fi
done
exec "$bin" "$@"
