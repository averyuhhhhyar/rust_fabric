"""Run the one platform-dependent disabled case outside the unmodified JUnit run."""

import os
import subprocess

from run import HERE

from upstream.results import origins

MAIN = "com.sk89q.worldedit.PlatformTransform"


def platform_transform(java, folder, artifact, tests):
    output = folder / "transform"
    output.mkdir()
    classes = output / "classes"
    compile_path = (folder / "compile.txt").read_text() + os.pathsep + str(tests)
    runtime = str(classes) + os.pathsep + (folder / "runtime.txt").read_text()
    subprocess.run(
        [
            java / "bin/javac",
            "-Xlint:all",
            "-Werror",
            "-proc:none",
            "-cp",
            compile_path,
            "-d",
            classes,
            HERE / "upstream/PlatformTransform.java",
        ],
        check=True,
    )
    log = output / "run.log"
    with log.open("w") as stream:
        result = subprocess.run(
            [
                java / "bin/java",
                "-ea",
                "--enable-native-access=ALL-UNNAMED",
                "-Xlog:class+load=info:file=classes-%p.log:level,tags",
                f"-Drustfabric.cache={output}/natives",
                "-cp",
                runtime,
                MAIN,
            ],
            cwd=output,
            stdin=subprocess.DEVNULL,
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=False,
        )
    observed = origins(output, artifact, [tests, classes])
    marker = "RUST_FABRIC_WORLDEDIT_TRANSFORM_DONE"
    passed = (
        result.returncode == 0
        and marker in log.read_text(errors="replace").splitlines()
        and "com.sk89q.worldedit.extent.transform.BlockTransformExtent" in observed
    )
    return {"result": "passed" if passed else "failed", "classes": observed}
