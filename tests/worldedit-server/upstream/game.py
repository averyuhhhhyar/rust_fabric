"""Use only the pinned server's game and libraries in WorldEdit candidate JVMs."""

import json
import os
import zipfile
from pathlib import Path

from run import ROOT, digest, shared_server_cache


def verified(path, checksum):
    if not path.is_file() or path.resolve() != path or digest(path) != checksum:
        raise ValueError(f"Missing or unexpected game dependency: {path.name}")
    return path


def game_classpath(server_cache=None):
    """Read a warm Loom cache. Never put the reference mod's libraries on this path."""
    pins = json.loads((ROOT / "versions/26.4.1-server.json").read_text())
    default = Path.home() / ".gradle"
    gradle = Path(os.getenv("GRADLE_USER_HOME", default)).resolve() / "caches"
    loom = gradle / "fabric-loom" / pins["minecraft"]
    server = verified(loom / "minecraft-server.jar", pins["server"])
    if server_cache is not None:
        # Linux uses the same private cache as the dedicated server tests.
        # TODO: Validate cache permissions on macOS and Windows before enabling reuse there.
        server_cache = shared_server_cache(server_cache, "dedicated")
        server_cache /= "server-v1-" + pins["server"]

    paths = []
    with zipfile.ZipFile(server) as archive:
        for group in ("versions", "libraries"):
            records = archive.read(f"META-INF/{group}.list").decode().splitlines()
            for row in records:
                checksum, coordinate, name = row.split("\t")
                relative = Path(name)
                if (
                    relative.is_absolute()
                    or ".." in relative.parts
                    or relative.suffix != ".jar"
                ):
                    raise ValueError("Unexpected game library path")
                # Detached callers do not need Netty's native transport plugins.
                if relative.name.startswith("netty-transport-native-"):
                    continue
                if server_cache is not None:
                    path = server_cache / group / relative
                elif group == "versions":
                    path = loom / "minecraft-extracted_server.jar"
                else:
                    module = gradle / "modules-2/files-2.1"
                    location = module.joinpath(*coordinate.split(":")[:3])
                    (path,) = location.glob(f"*/{relative.name}")
                paths.append(verified(path, checksum))
    return paths
