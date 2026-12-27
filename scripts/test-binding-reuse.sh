#!/usr/bin/env bash
# Rebuild a moved crate with both old and new sources present.
set -euo pipefail
script=$(cd "$(dirname "$0")/../crates/fabric-bindings" && pwd -P)/build.rs
base=$(mktemp -d "${TMPDIR:-/tmp}/fabric-binding-reuse.XXXXXXXX")
trap 'rm -rf -- "$base"' EXIT
base=$(cd "$base" && pwd -P)
mkdir "$base/a" "$base/b" "$base/target"
cd "$base"
export CARGO_TARGET_DIR="$base/target"
unset RUST_FABRIC_BINDINGS RUST_FABRIC_STATICS
for root in a b; do
    mkdir "$root/src"
    cp "$script" "$root/build.rs"
    cat >"$root/Cargo.toml" <<'TOML'
[package]
name = "binding-paths"
version = "0.1.0"
edition = "2024"
[workspace]
TOML
    cat >"$root/src/main.rs" <<'RS'
mod statics { include!(env!("RF_STATICS")); }
include!(env!("RF_BINDINGS"));
fn main() { println!("{} {}", statics::NAME, BINDING); }
RS
    echo "pub const NAME: &str = \"$root\";" >"$root/src/statics.rs"
    echo "const BINDING: &str = \"$root\";" >"$root/src/generated.rs"
done

probe() {
    cargo run --quiet --offline --manifest-path "$1/Cargo.toml"
}

test "$(probe a)" = 'a a'
# Cargo must recompile the crate while it may reuse its old build-script output.
echo '// fresh crate input' >>b/src/main.rs
test "$(probe b)" = 'b b'
echo 'pub const NAME: &str = "custom";' >custom.rs
export RUST_FABRIC_STATICS="$base/custom.rs"
test "$(probe b)" = 'custom b'
echo 'pub const NAME: &str = "updated";' >custom.rs
test "$(probe b)" = 'updated b'
unset RUST_FABRIC_STATICS
test "$(probe b)" = 'b b'

# Selected files remain absolute and may be updated at the same location.
mkdir selected
echo 'subset' >selected/options
echo 'const BINDING: &str = "only";' >selected/bindings.rs
export RUST_FABRIC_BINDINGS="$base/selected"
test "$(probe b)" = 'b only'
echo 'const BINDING: &str = "revised";' >selected/bindings.rs
test "$(probe b)" = 'b revised'
unset RUST_FABRIC_BINDINGS
test "$(probe b)" = 'b b'
