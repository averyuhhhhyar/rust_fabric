#!/usr/bin/env bash
# Exercise the same validation JAR on both renderers and with ray queries disabled.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/audit

# For diagnostic runs only. The stock AMD checkpoint extension writes the same
# four-byte marker repeatedly. Run this separate control to expose sync issues
# in the mod without exhausting the layer's duplicate limit on those markers.
sync=false
if [[ "${1:-}" == --sync ]]; then
    sync=true
    shift
fi
if (( $# > 0 )); then
    echo "Usage: scripts/test-vulkan.sh [--sync]" >&2
    exit 2
fi

cargo fabric build -p raytrace --features validation --debug
jar=target/fabric/raytrace-0.1.0-dev.jar
test_client() {
    local renderer=$1 mode=$2 log="target/audit/ray-$2.log"
    local flags=${JAVA_TOOL_OPTIONS:-}
    case "$mode" in
        sync) flags+=" -Drustfabric.tests.noAmdMarkers=true -Drustfabric.tests.fullHd=true" ;;
        unavailable) flags+=" -Drustfabric.vulkan.disableRayQuery=true" ;;
    esac
    JAVA_TOOL_OPTIONS="$flags" cargo fabric test -p raytrace --features validation \
        --client --renderer "$renderer" --jar "$jar" 2>&1 | tee "$log"
    if grep -Eq 'VUID-|Validation Error|hazard detected|panicked at' "$log"; then
        echo "Renderer validation failed. See $log" >&2
        exit 1
    fi
    grep -q 'RF_RAYTRACE_TEST_COMPLETE' "$log"
    grep -q 'RT_VIDEO preset=fancy vsync=false fps=unlimited render=16 simulation=12' "$log"
    grep -q 'RT_IDLE transitions=0' "$log"
    case "$mode" in
        vulkan|sync)
            for marker in DEVICE PIPELINES ACCELERATION TERRAIN MATCH RELEASED; do
                grep -q "^RUST_RAYTRACE_$marker" "$log"
            done
            [[ $(grep -c '^RUST_RAYTRACE_MATCH$' "$log") == 1 ]]
            [[ $(grep -c '^RUST_RAYTRACE_RELEASED$' "$log") == 1 ]]
            grep -Eq '^RUST_RAYTRACE_MEMORY dedicated_peak_bytes=[1-9][0-9]* dedicated_live_bytes=0$' "$log"
            [[ $(grep -c 'RT_EFFECT .* changed=' "$log") == 6 ]]
            grep -q 'RT_BOUNCES changed=' "$log"
            grep -q 'RT_IMAGE changed=' "$log"
            if [[ $mode == sync ]]; then
                grep -q 'RT_TEST_CONTROL no AMD checkpoints' "$log"
            fi
            ;;
        *)
            grep -q 'RT_DISABLED' "$log"
            if grep -q '^RUST_RAYTRACE_' "$log"; then
                echo "$mode unexpectedly used the ray tracing engine" >&2
                exit 1
            fi
            ;;
    esac
}

if $sync; then
    export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
    export VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT
    test_client vulkan sync
else
    test_client vulkan vulkan
    test_client vulkan unavailable
    test_client opengl opengl
fi
