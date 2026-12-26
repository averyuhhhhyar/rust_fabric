"""Package the unfiltered HelloWorld baseline with the current toolchain."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def control_target(root):
    # Cargo can configure a secondary build directory independently of the
    # final artifact directory. Resolve both through Cargo, including config
    # files and relative environment overrides, before writing anything.
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--offline", "--locked", "--no-deps", "--format-version=1"],
        cwd=root, text=True,
    ))
    target = (root / "target").resolve() / "inventory-control"
    if target.is_symlink():
        raise ValueError(f"Choose a separate directory in place of the symlink at {target}")
    for directory in ("target_directory", "build_directory"):
        selected = Path(metadata.get(directory, metadata["target_directory"])).resolve()
        if selected.is_relative_to(target):
            raise ValueError(
                f"Workspace {directory} {selected} collides with baseline output {target}. "
                "Choose another Cargo output directory for the workspace."
            )
    target.mkdir(parents=True, exist_ok=True)
    return target


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", action="store_true", help="Use host-specific CPU features")
    args = parser.parse_args()
    # The two crates intentionally share their package name and version.
    # Keep their probe and final Cargo outputs separate, including on reruns.
    try:
        target = control_target(ROOT)
    except ValueError as error:
        parser.error(str(error))
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())
    version = workspace["workspace"]["package"]["version"]
    profile = workspace["profile"]["release"]
    rustc = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split(": ", 1)[1] for line in rustc.splitlines() if line.startswith("host: "))

    # Keep this comparison out of the example's production feature set. The
    # original initializer, crate name, shared lockfile and release flags give
    # both runs the same generated namespace and compatible GameTest harness.
    build = subprocess.run(
        ["cargo", "build", "--locked", "--offline", "-p", "cargo-fabric",
         "--bin", "cargo-fabric", "--message-format=json-render-diagnostics"],
        cwd=ROOT, text=True, stdout=subprocess.PIPE, check=True,
    )
    [cli] = [
        message["executable"] for line in build.stdout.splitlines()
        if (message := json.loads(line)).get("executable")
        and message["target"]["name"] == "cargo-fabric"
    ]
    with tempfile.TemporaryDirectory(prefix="legacy-inventory-", dir=target) as temp:
        project = Path(temp)
        shutil.copyfile(HERE / "legacy.rs", project / "lib.rs")
        shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
        manifest = project / "Cargo.toml"
        api = json.dumps(str(ROOT / "crates" / "fabric"))
        flags = "\n".join(f"{key} = {json.dumps(value)}" for key, value in profile.items())
        manifest.write_text(f"""[workspace]
resolver = "3"
[package]
name = "hello-world"
description = "Print the contents of a player's inventory once per opening."
version = "{version}"
edition = "2024"
publish = false
[lib]
path = "lib.rs"
crate-type = ["cdylib"]
[dependencies]
fabric = {{ path = {api}, features = ["mc-26-4-1"] }}
[profile.release]
{flags}
""")
        subprocess.run(
            [cli, "--offline", "build", "--manifest-path", str(manifest),
             *(["--native"] if args.native else ["--target", host])],
            cwd=ROOT, check=True,
            env={**os.environ, "CARGO_TARGET_DIR": str(target), "CARGO_BUILD_BUILD_DIR": str(target)},
        )


if __name__ == "__main__":
    main()
