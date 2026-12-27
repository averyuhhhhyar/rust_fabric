#!/usr/bin/env bash
# Reproduce Fabric API's own checks in a dedicated checkout. Never publish.
set -euo pipefail
cd "$(dirname "$0")/.."
# --offline requires a prepared source checkout and populated tool caches.
# --cli=/absolute/path selects a trusted cargo-fabric binary without a rebuild.
cli=(cargo fabric)
gradle_args=(--console=plain --continue)
offline=false
games_only=false
for option in "$@"; do
    case $option in
        --games-only) games_only=true ;;
        --offline) offline=true ;;
        --cli=/*)
            binary=${option#--cli=}
            if [[ ! -f "$binary" || ! -x "$binary" ]]; then
                echo "Expected an executable cargo-fabric binary: $binary" >&2
                exit 2
            fi
            cli=("$binary" fabric)
            ;;
        *)
            echo "Usage: $0 [--games-only] [--offline] [--cli=/absolute/path]" >&2
            exit 2
            ;;
    esac
done
if [[ $offline == true ]]; then
    export CARGO_NET_OFFLINE=true
    cli=(env RUSTUP_AUTO_INSTALL=0 "${cli[@]}" --offline)
    gradle_args+=(--offline)
fi

# Share the same optional host runner as cargo fabric run/test. Reserve
# before touching a shared game profile and keep both backends sequential.
runner=$("${cli[@]}" doctor --print game-runner)
if [[ -n "$runner" && "${RUST_FABRIC_ACTIVE_GAME_RUNNER:-}" != "$runner" ]]; then
    export RUST_FABRIC_ACTIVE_GAME_RUNNER="$runner"
    exec "$runner" game -- bash "$PWD/scripts/test-upstream.sh" "$@"
fi
audit="$PWD/target/audit"
source_dir="$audit/fabric-upstream"
revision=005c6718f5bbd3ac6214bcee6911586a837ea006
mkdir -p "$audit"
if [[ ! -d "$source_dir/.git" ]]; then
    if [[ $offline == true ]]; then
        echo "Offline testing requires the pinned Fabric checkout at $source_dir" >&2
        exit 1
    fi
    git clone --single-branch --depth 1 --branch 0.170.1+26.4.1 https://github.com/FabricMC/fabric.git "$source_dir"
fi
[[ $(git -C "$source_dir" rev-parse HEAD) == "$revision" ]] || exit 1
# Provision the pinned tools through the framework, including on a clean host.
"${cli[@]}" generate --check
JAVA_HOME=$("${cli[@]}" doctor --print java-home)
export JAVA_HOME
gradle="$("${cli[@]}" doctor --print gradle-home)/bin/gradle"
cd "$source_dir"
mkdir -p run
result=0
run_check() {
    local report=$1
    shift
    echo "Running $report"
    if "$gradle" "${gradle_args[@]}" "$@" >"$audit/$report.log" 2>&1; then
        tail -n 4 "$audit/$report.log"
    else
        result=1
        tail -n 30 "$audit/$report.log"
    fi
}
if [[ $games_only == false ]]; then
    run_check upstream check build outJar :build-logic:check
fi
run_check upstream-server runGametest --rerun --warning-mode=fail
grep -q 'All .* required tests passed' "$audit/upstream-server.log" || result=1
if grep -q '^eula=true' run/eula.txt 2>/dev/null; then
    run_check upstream-auto runAutoTestServer --rerun --warning-mode=fail
    for backend in opengl vulkan; do
        printf 'version:999999\npreferredGraphicsBackend:"%s"\n' "$backend" >run/options.txt
        run_check "upstream-$backend" runClientGametest --warning-mode=fail --rerun
        if ! grep -qi "Using graphics backend $backend" "$audit/upstream-$backend.log"; then
            echo "Could not verify $backend activation" >&2
            result=1
        fi
    done
else
    echo "Multiplayer tests require your acceptance of the Minecraft EULA in $source_dir/run/eula.txt" >&2
    result=1
fi
run_check upstream-resources generateResources --warning-mode=fail
git diff --exit-code
exit "$result"
