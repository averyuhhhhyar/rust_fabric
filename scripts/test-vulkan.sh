#!/usr/bin/env bash
# Exercise the same compiled mod on both renderers, on a display with Vulkan.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/audit
args=(test -p raytrace --features validation --client)
cargo fabric build -p raytrace --features validation --debug
jar=target/fabric/raytrace-0.1.0-dev.jar
for renderer in vulkan opengl; do
    log="target/audit/ray-$renderer.log"
    cargo fabric "${args[@]}" --renderer "$renderer" --jar "$jar" 2>&1 | tee "$log"
    if grep -Eq 'VUID-|Validation Error|panicked at' "$log"; then
        echo "Renderer validation failed, see $log" >&2
        exit 1
    fi
    if [[ "$renderer" == vulkan ]]; then
        [[ $(grep -c '^RUST_RAYTRACE_MATCH$' "$log") == 1 ]]
        [[ $(grep -c '^RUST_RAYTRACE_RELEASED$' "$log") == 1 ]]
    elif grep -q '^RUST_RAYTRACE_' "$log"; then
        echo "OpenGL unexpectedly entered the Vulkan hook" >&2
        exit 1
    fi
done
