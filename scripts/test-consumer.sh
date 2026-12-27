#!/usr/bin/env bash
# Linux standalone test. Run in a fresh, user-supplied temporary directory.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
base=$(realpath "${1:?pass an empty temporary directory}")
[[ -d $base && ! -e "$base/bin" && ! -e "$base/cache" && ! -e "$base/cold-mod" ]]
mkdir "$base/bin"
cargo install --locked --debug --path crates/cargo-fabric --root "$base"
for tool in cc gcc as ar ld ld.bfd git grep sed tee touch; do
    ln -s "$(command -v "$tool")" "$base/bin/$tool"
done
unset JAVA_HOME JDK_HOME GRADLE_HOME RUST_FABRIC_JDK CARGO_TARGET_DIR
unset JAVA_TOOL_OPTIONS _JAVA_OPTIONS JDK_JAVA_OPTIONS JDK_JAVAC_OPTIONS
export RUST_FABRIC_HOME="$base/cache"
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
    cargo fabric build --debug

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
    cargo fabric build
    cargo fabric --offline test --jar target/fabric/cold-mod-0.1.0.jar
    cargo fabric doctor --print gradle-home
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
cargo fabric test --jar target/fabric/cold-mod-0.1.0-dev.jar
cargo fabric --offline test --jar target/fabric/cold-mod-0.1.0.jar
