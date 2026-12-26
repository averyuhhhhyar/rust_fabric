"""Verify a real mod release and its Cargo Fabric receipt before a paired JVM trial."""
import hashlib
import json
import platform
import zipfile

from run import sha256


def host():
    system = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}.get(platform.system())
    cpu = {"x86_64": "x86_64", "amd64": "x86_64", "aarch64": "aarch64",
           "arm64": "aarch64"}.get(platform.machine().lower())
    if not system or not cpu:
        raise ValueError(f"Unsupported host {platform.system()} {platform.machine()}")
    return f"{system}-{cpu}"


def check(jar, *, native_cpu=False):
    """Require release compilation and a matching target CPU policy."""
    path = jar.with_suffix(".bindings.json")
    receipt = json.loads(path.read_text())
    if receipt.get("jar_sha256") != sha256(jar):
        raise ValueError(f"{jar} does not match its build receipt")
    compilation = receipt.get("compilation") or {}
    if compilation.get("profile") != "release" or compilation.get("native_cpu") is not native_cpu:
        expected = "host CPU" if native_cpu else "portable"
        raise ValueError(f"{jar} needs a {expected} release build with a current receipt")
    build = receipt.get("build") or {}
    if (build.get("args") != [] or build.get("debuginfo") is not False
            or build.get("profile") not in (None, "release")):
        raise ValueError(f"{jar} has unknown compiler overrides")
    natives = {}
    with zipfile.ZipFile(jar) as z:
        for entry in z.infolist():
            if entry.is_dir() or not entry.filename.startswith("natives/"):
                continue
            _, target, _ = entry.filename.split("/")
            if target in natives:
                raise ValueError(f"Duplicate native binaries for {target} in {jar}")
            with z.open(entry) as stream:
                natives[target] = hashlib.file_digest(stream, "sha256").hexdigest()
    if native_cpu and len(natives) != 1:
        raise ValueError(f"{jar} has multiple platforms in a host CPU build")
    if host() not in natives or sorted(natives) != sorted(receipt.get("platforms") or []):
        raise ValueError(f"{jar} has missing or unexpected host platforms")
    return {
        "jar_sha256": receipt["jar_sha256"], "receipt_sha256": sha256(path),
        "compilation": compilation, "build": build,
        "natives": natives, "selection": receipt["selection"], "filters": receipt.get("filters", {}),
    }


def require_same_native(left, right):
    """A Java-only comparison needs the same target, selected API and native bytes."""
    for field in ("natives", "selection", "filters", "compilation"):
        if left[field] != right[field]:
            raise ValueError(f"JVM comparison changed {field}")
