"""Diagnostics for isolated benchmark JVMs. No profiler dependency in normal builds."""
from contextlib import contextmanager
import hashlib
import io
import json
from pathlib import Path
import platform
import re
from tempfile import TemporaryDirectory
import zipfile

ASYNC = {
    "async-cpu": ("cpu", ["jdk.ExecutionSample", "jdk.NativeMethodSample"]),
    "async-wall": ("wall", ["profiler.WallClockSample", "jdk.ExecutionSample"]),
    "async-alloc": ("alloc", ["jdk.ObjectAllocationInNewTLAB", "jdk.ObjectAllocationOutsideTLAB"]),
}
MODES = ["timing", "jit", "gc", "jfr", "nmt", *ASYNC]


def agent_resource(system, arch):
    arch = {"x86_64": "x64", "amd64": "x64", "aarch64": "arm64", "arm64": "arm64"}.get(arch.lower())
    if arch and system in ("Linux", "Darwin"):
        folder = "macos" if system == "Darwin" else f"linux-{arch}"
        return f"{folder}/libasyncProfiler.so"
    raise ValueError("This async-profiler artifact supports x64 and ARM64 Linux and macOS. Try --profile jfr.")


@contextmanager
def native_agent(out, manifest, jar, meta):
    """Extract only the appropriate native image from the verified development lock."""
    if any(c in str(out) for c in ",=%"):
        raise ValueError("Use a profile directory without commas, equals or percent signs")
    resource = agent_resource(platform.system(), platform.machine())
    lock = json.loads(manifest.read_text())
    [root] = lock["groups"]["async-profiler"]
    [pin] = [row for row in lock["artifacts"] if row["coordinate"] == root]
    data = jar.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != pin["sha256"]:
        raise ValueError("Profiler digest differs from the dependency lock")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        image = z.read(resource)
    meta["agent"] = {"coordinate": root, "jar_sha256": digest, "image": resource,
                     "image_sha256": hashlib.sha256(image).hexdigest()}
    with TemporaryDirectory(dir=out, prefix=".diagnostics-") as temp:
        file = Path(temp) / "libasyncProfiler.so"
        file.write_bytes(image)
        yield file


def agent_option(mode, agent, prefix):
    event, _ = ASYNC[mode]
    return f"-agentpath:{agent}=start,event={event},file={prefix}.jfr"


def validate_jfr(mode, prefix, jfr, output):
    """Require a readable recording and the expected sample type for this experiment."""
    summary = output([str(jfr), "summary", f"{prefix}.jfr"])
    Path(f"{prefix}.jfr.txt").write_text(summary)
    if mode in ASYNC:
        _, events = ASYNC[mode]
        samples = {name: int(count) for name, count in re.findall(
            r"^\s*([\w.]+)\s+(\d+)\s+\d+\s*$", summary, re.MULTILINE)}
        if not any(samples.get(event) for event in events):
            raise ValueError(f"No {mode} samples in {prefix}.jfr. Check JVM logs and the trial duration.")
