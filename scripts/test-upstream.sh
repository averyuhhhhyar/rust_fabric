#!/usr/bin/env bash
# Reproduce Fabric API's own checks in a dedicated checkout. Never publish.
set -euo pipefail
cd "$(dirname "$0")/.."
# Share the same optional host runner as cargo fabric run/test. Reserve
# before touching a shared game profile and keep both backends sequential.
runner=$(cargo fabric doctor --print game-runner)
if [[ -n "$runner" && "${RUST_FABRIC_ACTIVE_GAME_RUNNER:-}" != "$runner" ]]; then
    export RUST_FABRIC_ACTIVE_GAME_RUNNER="$runner"
    exec "$runner" game -- bash "$PWD/scripts/test-upstream.sh" "$@"
fi
audit="$PWD/target/audit"
source_dir="$audit/fabric-upstream"
revision=005c6718f5bbd3ac6214bcee6911586a837ea006
mkdir -p "$audit"
if [[ ! -d "$source_dir/.git" ]]; then
    git clone --single-branch --depth 1 --branch 0.170.1+26.4.1 https://github.com/FabricMC/fabric.git "$source_dir"
fi
[[ $(git -C "$source_dir" rev-parse HEAD) == "$revision" ]] || exit 1
# Provision the pinned tools through the framework, including on a clean host.
cargo fabric generate --check
JAVA_HOME=$(cargo fabric doctor --print java-home)
export JAVA_HOME
gradle="$(cargo fabric doctor --print gradle-home)/bin/gradle"
cd "$source_dir"
mkdir -p run
result=0
run_check() {
    local report=$1
    shift
    echo "Running $report"
    if "$gradle" --console=plain --continue "$@" >"$audit/$report.log" 2>&1; then
        tail -n 4 "$audit/$report.log"
    else
        result=1
        tail -n 30 "$audit/$report.log"
    fi
}
if [[ ${1:-} != --games-only ]]; then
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
