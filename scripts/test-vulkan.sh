#!/usr/bin/env bash
# Exercise the same validation JAR on both renderers and with ray queries disabled.
set -euo pipefail
cd "$(dirname "$0")/.."

# For diagnostic runs only. The stock AMD checkpoint extension writes the same
# four-byte marker repeatedly. Run this separate control to expose sync issues
# in the mod without exhausting the layer's duplicate limit on those markers.
sync=false
cold=false
keep=false
for arg in "$@"; do
    case "$arg" in
        --sync) sync=true ;;
        --cold) cold=true ;;
        --keep) keep=true ;;
        *) echo "Usage: scripts/test-vulkan.sh [--sync|--cold] [--keep]" >&2; exit 2 ;;
    esac
done
if $sync && $cold; then
    echo 'Run --sync and --cold separately' >&2
    exit 2
fi

# Match Cargo Fabric even when the workspace changes version or redirects
# target-dir through an environment variable or Cargo configuration.
published=$(cargo metadata --no-deps --format-version 1 | python3 -c '
import json, sys
from pathlib import Path
meta = json.load(sys.stdin)
version, = (p["version"] for p in meta["packages"] if p["name"] == "raytrace")
print(Path(meta["target_directory"]) / "fabric" / f"raytrace-{version}-dev.jar")
')
base=${RUST_FABRIC_TEST_ROOT:-${published%/fabric/*}/audit}
if [[ $base != /* ]]; then
    echo 'RUST_FABRIC_TEST_ROOT must be absolute' >&2
    exit 2
fi
mkdir -p "$base"
base=$(cd -- "$base" && pwd -P)
run=$(mktemp -d "$base/raytrace.XXXXXXXX")
echo "Ray tracing test output in $run"

cargo fabric build -p raytrace --features validation --debug 2>&1 | tee "$run/build.log"
# Snapshot this build once. A later build must not change the control JAR.
jar="$run/${published##*/}"
cp -- "$published" "$jar"

test_client() {
    local renderer=$1 mode=$2 log="$run/$2.log" profile identity
    profile=$(mktemp -d "$run/$mode.XXXXXXXX")
    if ! $keep; then
        identity=$(stat -c '%d:%i' -- "$profile")
    fi
    local flags=${JAVA_TOOL_OPTIONS:-}
    case "$mode" in
        cold)
            local config="$profile/raytrace/client-$renderer/config"
            mkdir -p -- "$config"
            printf 'enabled=false\n' >"$config/rust-raytrace.properties"
            flags+=" -Drustfabric.tests.coldDisabled=true -Drustfabric.tests.fullHd=true"
            ;;
        sync) flags+=" -Drustfabric.tests.noAmdMarkers=true -Drustfabric.tests.fullHd=true" ;;
        unavailable) flags+=" -Drustfabric.vulkan.disableRayQuery=true" ;;
    esac
    RUST_FABRIC_TEST_ROOT="$profile" JAVA_TOOL_OPTIONS="$flags" \
        cargo fabric test -p raytrace --features validation \
        --client --renderer "$renderer" --jar "$jar" 2>&1 | tee "$log"
    if grep -Eiq 'VUID-|Validation Error|SYNC-HAZARD|hazard detected|panicked at' "$log"; then
        echo "Renderer validation failed. See $log" >&2
        exit 1
    fi
    grep -q 'RF_RAYTRACE_TEST_COMPLETE' "$log"
    # Both unsupported runs reach Continue. An OpenGL fallback in the
    # no-ray-query Vulkan run would silently test the same backend twice.
    if [[ $(grep -c 'RT_VIDEO ' "$log") != 1 ]] ||
        ! grep -Eiq "RT_VIDEO preset=fancy vsync=false fps=unlimited render=16 simulation=12 backend=$renderer$" "$log"; then
        echo "Expected one $renderer video check in $mode. See $log" >&2
        exit 1
    fi
    grep -q 'RT_IDLE transitions=0' "$log"
    case "$mode" in
        cold)
            # A frame counter alone would miss eager device or shader work.
            awk '
                /RT_COLD enable$/ { enabled++ }
                /^RUST_RAYTRACE_/ && !enabled { early=1 }
                /^RUST_RAYTRACE_DEVICE / { devices++ }
                /^RUST_RAYTRACE_PIPELINES count=3 ms=[1-9][0-9]*$/ { compiled++ }
                END { exit early || enabled != 1 || devices != 1 || compiled != 1 }
            ' "$log"
            [[ $(grep -c 'RT_IDLE transitions=0' "$log") == 2 ]]
            grep -q 'RT_COLD resumed world=[1-9]' "$log"
            grep -q '^RUST_RAYTRACE_TERRAIN ' "$log"
            [[ $(grep -c '^RUST_RAYTRACE_RELEASED$' "$log") == 1 ]]
            [[ $(grep -Ec '^RUST_RAYTRACE_MEMORY dedicated_peak_bytes=[1-9][0-9]* dedicated_live_bytes=0$' "$log") == 1 ]]
            ;;
        vulkan|sync)
            for marker in DEVICE PIPELINES ACCELERATION TERRAIN; do
                grep -q "^RUST_RAYTRACE_$marker" "$log"
            done
            [[ $(grep -c '^RUST_RAYTRACE_MATCH$' "$log") == 1 ]]
            # At shutdown the Vulkan loader can write its newline after
            # Rust's marker on the merged stream. Only allow that prefix.
            local closing='^RUST_RAYTRACE_'
            if [[ $mode == sync ]]; then
                closing='^(\[Vulkan Loader\] DEBUG \| LAYER: +Unloading layer library .+\.so(\.[0-9]+)*)?RUST_RAYTRACE_'
            fi
            [[ $(grep -Ec "${closing}RELEASED$" "$log") == 1 ]]
            [[ $(grep -Ec "${closing}MEMORY dedicated_peak_bytes=[1-9][0-9]* dedicated_live_bytes=0$" "$log") == 1 ]]
            [[ $(grep -Ec "${closing}HISTORY fresh=[1-9][0-9]* reused=[1-9][0-9]*$" "$log") == 1 ]]
            [[ $(grep -c 'RT_EFFECT .* changed=' "$log") == 6 ]]
            grep -q 'RT_BOUNCES changed=' "$log"
            [[ $(grep -c 'RT_REFLECTED levels=' "$log") == 1 ]]
            grep -q 'RT_IMAGE changed=' "$log"
            if [[ $mode == sync ]]; then
                grep -q 'RT_TEST_CONTROL no AMD checkpoints' "$log"
                # Listing a layer or requesting it in the environment does
                # not prove the loader inserted it on Minecraft's device.
                for level in instance device; do
                    if ! grep -Eq "Insert(ed)? $level layer .*VK_LAYER_KHRONOS_validation" "$log"; then
                        echo "Vulkan loader did not confirm validation layer on the $level. See $log" >&2
                        exit 1
                    fi
                done
            elif grep -q 'RT_TEST_CONTROL no AMD checkpoints' "$log"; then
                echo "The normal Vulkan run unexpectedly disabled AMD checkpoints. See $log" >&2
                exit 1
            fi
            ;;
        *)
            grep -q 'RT_DISABLED' "$log"
            if grep -q 'RUST_RAYTRACE_' "$log"; then
                echo "$mode unexpectedly used the ray tracing engine" >&2
                exit 1
            fi
            ;;
    esac

    # Only a successful synchronous test and all checks above reach cleanup.
    # TODO for Windows and macOS: verify client shutdown and replace these
    # GNU file identity checks and filesystem guards before enabling cleanup.
    if ! $keep; then
        local shots="$profile/raytrace/client-$renderer/screenshots"
        local saved="$run/$mode-screenshots"
        if [[ -L $profile || ! -O $profile || $(stat -c '%d:%i' -- "$profile") != "$identity" ||
              -L $shots || ! -d $shots || $(realpath -e -- "$shots") != "$shots" ||
              -e $saved || -L $saved ]]; then
            echo "Unexpected test profile. Preserving $profile" >&2
            exit 1
        fi
        mv -T -- "$shots" "$saved"
        rm -r --one-file-system -- "$profile"
    fi
}

if $cold; then
    test_client vulkan cold
elif $sync; then
    export VK_LOADER_DEBUG=layer
    export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
    export VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT
    test_client vulkan sync
else
    test_client vulkan vulkan
    test_client vulkan unavailable
    test_client opengl opengl
fi
