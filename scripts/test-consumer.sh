#!/usr/bin/env bash
# Linux standalone test. Run in a fresh, user-supplied temporary directory.
set -euo pipefail
if (( $# < 1 || $# > 3 )) || [[ $# -ge 2 && $2 != --linux-only ]] ||
    [[ $# == 3 && $3 != --offline ]]; then
    echo "Usage: $0 EMPTY_DIRECTORY [--linux-only [--offline]]" >&2
    exit 2
fi
release_args=()
release_jar=target/fabric/cold-mod-0.1.0.jar
if (( $# >= 2 )); then
    if [[ $(uname -sm) != 'Linux x86_64' ]]; then
        echo '--linux-only requires a Linux x86-64 host' >&2
        exit 2
    fi
    release_args=(--target linux-x86_64)
    release_jar=target/fabric/cold-mod-0.1.0-linux-x86_64.jar
fi

cd "$(dirname "$0")/.."
root=$(pwd -P)
base=$(realpath -- "${1:?pass an empty temporary directory}")
# A nested fixture inherits the workspace's cargo fabric alias and runs the
# source checkout instead of the newly installed subcommand.
if [[ $base == "$root" || $base == "$root"/* ]]; then
    echo 'Choose a temporary directory outside the framework checkout' >&2
    exit 2
fi
[[ -d $base && ! -e "$base/bin" && ! -e "$base/cache" && ! -e "$base/cold-mod" ]]
network=()
if (( $# == 3 )); then
    if [[ ${RUST_FABRIC_HOME-} != /* || ! -d $RUST_FABRIC_HOME/downloads ]]; then
        echo '--offline requires an absolute RUST_FABRIC_HOME with cached downloads' >&2
        exit 2
    fi
    cache=$(realpath -- "$RUST_FABRIC_HOME")
    if [[ $cache == "$base" || $cache == "$base"/* || $base == "$cache"/* ]]; then
        echo 'Keep the shared cache and the disposable fixture separate' >&2
        exit 2
    fi
    # Cargo and Cargo Fabric resolve dependencies independently.
    export CARGO_NET_OFFLINE=true
    network=(--offline)
else
    export RUST_FABRIC_HOME="$base/cache"
fi
mkdir "$base/bin" "$base/install-target"
unset CARGO_BUILD_TARGET CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR CARGO_TARGET_DIR
cargo install --locked --debug --path crates/cargo-fabric --root "$base" --target-dir "$base/install-target"
for tool in cc gcc as ar ld ld.bfd git grep sed tee touch mkdir ln rm cp; do
    ln -s "$(command -v "$tool")" "$base/bin/$tool"
done
unset JAVA_HOME JDK_HOME GRADLE_HOME RUST_FABRIC_JDK
unset JAVA_TOOL_OPTIONS _JAVA_OPTIONS JDK_JAVA_OPTIONS JDK_JAVAC_OPTIONS
export CARGO_TARGET_DIR="$base/cold-mod/target"
cd "$base"
(
    export PATH="$base/bin:${CARGO_HOME:-$HOME/.cargo}/bin"
    for tool in java javac gradle mvn; do
        if command -v "$tool"; then exit 1; fi
    done
    cargo fabric new cold-mod
    cd cold-mod
    test -s .agents/skills/cargo-fabric/SKILL.md
    test -s .agents/skills/cargo-fabric/agents/openai.yaml
    cargo fabric init
    cargo fabric skill
    cargo fabric "${network[@]}" build --debug

    # An ordinary Rust edit changes only the library and its digest. A stale
    # library would hit the whole-JAR fast path and fail the first check.
    check_native_edit() {
        local log="$base/$1.log"
        grep -Fq "{} $1" src/lib.rs
        cargo fabric --offline build --debug 2>&1 | tee "$log"
        grep -Fxq 'Reusing verified Java adapters' "$log"
        grep -Eq '^Reused [1-9][0-9]* verified JAR entries, encoded 2$' "$log"
    }
    sed -i 's/{} loaded/{} rebuilt/' src/lib.rs
    check_native_edit rebuilt
    # Reproduce an archive restoring a different, same-size file with an
    # older timestamp than both the discovery and final Cargo outputs.
    sed -i 's/{} rebuilt/{} changed/' src/lib.rs
    touch -t 200001010000 src/lib.rs
    check_native_edit changed
    cargo fabric --offline build --debug 2>&1 | tee "$base/unchanged.log"
    grep -Fxq 'Reusing verified mod JAR' "$base/unchanged.log"

    cargo fabric --offline test --jar target/fabric/cold-mod-0.1.0-dev.jar
    cargo fabric "${network[@]}" build "${release_args[@]}"
    cargo fabric --offline test --jar "$release_jar"
    cargo fabric "${network[@]}" doctor --print gradle-home
)
cd cold-mod
cmp .agents/skills/cargo-fabric/SKILL.md "$root/crates/cargo-fabric/templates/SKILL.md.in"
cmp .agents/skills/cargo-fabric/agents/openai.yaml "$root/crates/cargo-fabric/templates/openai.yaml.in"
git rev-parse --is-inside-work-tree
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked

# This test uses an API absent from the mod itself. Discovery must find the
# test-only method, resolve it once and reuse the verified inputs offline.
cat >>src/lib.rs <<'RS'

#[test]
fn translated_only_in_a_test() {
    assert_eq!(fabric::statics::mth::square_i32(-13), Ok(169));
}
RS
export PATH="$base/bin:${CARGO_HOME:-$HOME/.cargo}/bin"
cargo fabric "${network[@]}" test --jar target/fabric/cold-mod-0.1.0-dev.jar
(
    # The caller can build a separate manifest from a directory where
    # target/ is unavailable. A file blocks accidental writes even as root.
    mkdir "$base/elsewhere"
    cd "$base/elsewhere"
    # Keep the scaffold's rustflags so Cargo can reuse the test dependencies.
    mkdir .cargo
    cp "$base/cold-mod/.cargo/config.toml" .cargo/
    : > target
    cargo fabric --offline test --manifest-path "$base/cold-mod/Cargo.toml" \
        --jar "$base/cold-mod/$release_jar"
    [[ -f target ]]
)

# TODO: test native directory aliases and extraction paths on Windows and
# macOS separately. This Linux check uses symlinks and the loaded .so.
if [[ ${2-} == --linux-only ]]; then
    mkdir messages
    ln -s ../messages src/linked
    printf '\nmod linked;\n' >>src/lib.rs
    sed -i 's/env!("CARGO_PKG_NAME")/linked::MESSAGE/' src/lib.rs
    grep -Fq 'linked::MESSAGE' src/lib.rs
    locked=$(git hash-object Cargo.lock)
    jdk=$(cargo fabric --offline doctor --print java-home)
    dev_jar="$PWD/target/fabric/cold-mod-0.1.0-dev.jar"
    for label in amber ivory; do
        marker="rf-linked-$label"
        log="$base/linked-$label.log"
        # Only the linked source changes between these builds. Its byte
        # length and historical timestamp stay identical.
        printf 'pub const MESSAGE: &str = "%s";\n' "$marker" >messages/mod.rs
        touch -t 200001010000 messages/mod.rs
        cargo fabric --offline build --debug 2>&1 | tee "$log"
        grep -Fxq 'Reusing verified Java adapters' "$log"
        grep -Eq '^Reused [1-9][0-9]* verified JAR entries, encoded 2$' "$log"

        cargo fabric --offline test --jar target/fabric/cold-mod-0.1.0-dev.jar
        [[ ! -e target/fabric/natives ]]
        # The verifier already checked the digest and loaded this JAR.
        # Inspect its Linux member independently of any prior extraction.
        (
            mkdir "$base/check-$label"
            cd "$base/check-$label"
            member=natives/linux-x86_64/libcold-mod.so
            "$jdk/bin/jar" --extract --file "$dev_jar" "$member"
            grep -aFq "$marker" "$member"
            rm -- "$member"
        )
        [[ $(git hash-object Cargo.lock) == "$locked" ]]
    done
    cargo fabric --offline build --debug 2>&1 | tee "$base/linked-unchanged.log"
    grep -Fxq 'Reusing verified mod JAR' "$base/linked-unchanged.log"
fi
