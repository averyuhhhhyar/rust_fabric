"""Offline controls for the WorldEdit release archive, without a game process."""

import hashlib
import json
import stat
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import check_release as release


class Release(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.jar = Path(directory.name) / "worldedit.jar"
        self.package = {
            "version": "test",
            "license": "GPL-3.0-or-later",
            "metadata": {"fabric": {"mixins": list(release.MIXINS)}},
        }
        self.metadata = {
            "id": "rustedit",
            "name": "RustEdit",
            "breaks": {"worldedit": "*"},
            "mixins": list(release.MIXINS),
            "version": "test",
            "license": self.package["license"],
        }
        # Use a fixed adapter set so the selection controls are independent
        # of the current example's optional Java dependencies.
        example = self.jar.parent / "example"
        (example / "resources").mkdir(parents=True)
        (example / "Cargo.toml").touch()
        for name in ("LICENSE.txt", "NOTICE.txt", *release.MIXINS):
            (example / "resources" / name).write_bytes(
                (release.EXAMPLE / "resources" / name).read_bytes()
            )
        bridge = example / "bridge"
        adapter = bridge / "com/sk89q/worldedit/Example.java"
        adapter.parent.mkdir(parents=True)
        adapter.touch()
        for config in release.MIXINS.values():
            root = bridge.joinpath(*config["package"].split("."))
            root.mkdir(parents=True)
            for owner in config.get("server", []) + config.get("mixins", []):
                (root / f"{owner}.java").touch()
        self.enterContext(patch.object(release, "EXAMPLE", example))
        self.owners = [
            ".".join(source.relative_to(bridge).with_suffix("").parts)
            for source in bridge.rglob("*.java")
        ] + ["dev.rustfabric.examples.rustedit.NativeBridge"]
        self.files = {
            "META-INF/MANIFEST.MF": b"Manifest-Version: 1.0\r\n\r\n",
            "fabric.mod.json": json.dumps(self.metadata).encode(),
            release.NATIVE: b"fixture",
            release.CHECKSUM: hashlib.sha256(b"fixture").digest(),
        }
        for path in ("LICENSE.txt", "NOTICE.txt", *release.MIXINS):
            self.files[path] = (release.EXAMPLE / "resources" / path).read_bytes()
        for owner in self.owners:
            self.files[owner.replace(".", "/") + ".class"] = b"fixture"

    def check(self, *, stale=False, extra=None):
        with zipfile.ZipFile(self.jar, "w") as archive:
            for name, data in self.files.items():
                archive.writestr(name, data)
            if extra is not None:
                archive.writestr(extra, b"fixture")
        digest = hashlib.sha256(self.jar.read_bytes()).hexdigest()
        report = {
            "jar_sha256": "stale" if stale else digest,
            "platforms": [release.PLATFORM],
            "compilation": {"profile": "release", "native_cpu": False},
            "generated_classes": self.owners,
            "hooks": getattr(self, "hooks", []),
        }
        self.jar.with_suffix(".bindings.json").write_text(json.dumps(report))
        with patch.object(
            release.tomllib, "loads", return_value={"package": self.package}
        ):
            self.assertEqual(release.check(self.jar), digest)

    def test_mixin_inventory(self):
        self.check()
        with (
            patch.dict(self.package["metadata"]["fabric"], {"mixins": []}),
            self.assertRaisesRegex(ValueError, "mixin selection"),
        ):
            self.check()
        for name in release.MIXINS:
            with (
                self.subTest(name=name),
                patch.dict(self.files, {name: b"{}"}),
                self.assertRaisesRegex(ValueError, "Resource mismatch"),
            ):
                self.check()
            path = release.EXAMPLE / "resources" / name
            path.write_bytes(b"{}")
            with (
                patch.dict(self.files, {name: b"{}"}),
                self.assertRaisesRegex(ValueError, "mixin configuration"),
            ):
                self.check()
            path.write_bytes(self.files[name])
        self.owners.remove("dev.rustfabric.worldedit.mixin.TickTime")
        with self.assertRaisesRegex(ValueError, "Missing mixin class"):
            self.check()

    def test_generated_wrappers_match_hooks(self):
        key = "0123456789abcdef01234567"
        self.hooks = [{"id": key, "action": "export"}]
        with self.assertRaisesRegex(ValueError, "hook"):
            self.check()
        owner = "org.rustfabric.generated.H" + key
        self.owners.append(owner)
        self.files[owner.replace(".", "/") + ".class"] = b"fixture"
        self.check()
        self.hooks *= 2
        with self.assertRaisesRegex(ValueError, "hook"):
            self.check()
        self.hooks = [{"id": key, "action": "reflect"}]
        with self.assertRaisesRegex(ValueError, "Foreign"):
            self.check()

    def test_receipt_resources_and_metadata(self):
        self.check()
        with self.assertRaisesRegex(ValueError, "receipt"):
            self.check(stale=True)
        for path in (
            "LICENSE.txt",
            "NOTICE.txt",
            release.CHECKSUM,
            "META-INF/MANIFEST.MF",
        ):
            with (
                self.subTest(path=path),
                patch.dict(self.files, {path: b"bad"}),
                self.assertRaisesRegex(ValueError, "Resource mismatch"),
            ):
                self.check()
        for field in (
            {"license": "other"},
            {"jars": ["extra.jar"]},
            {"mixins": ["unknown.json"]},
        ):
            self.files["fabric.mod.json"] = json.dumps(self.metadata | field).encode()
            with self.assertRaisesRegex(ValueError, "metadata"):
                self.check()

    def test_only_expected_regular_entries(self):
        for path in (
            "../escape",
            "/outside",
            "a\\b",
            "extra.jar",
            "net/minecraft/Fake.class",
        ):
            with self.subTest(path=path), self.assertRaises(ValueError):
                self.check(extra=path)
        link = zipfile.ZipInfo("link")
        link.external_attr = stat.S_IFLNK << 16
        with self.assertRaisesRegex(ValueError, "entry"):
            self.check(extra=link)
        with (
            self.assertWarns(UserWarning),
            self.assertRaisesRegex(ValueError, "repeated"),
        ):
            self.check(extra="NOTICE.txt")
        self.owners.append("com.sk89q.worldedit.Other")
        with self.assertRaisesRegex(ValueError, "adapter"):
            self.check(extra="com/sk89q/worldedit/Other.class")

    def test_compatibility_owners_and_packaged_registry_bytes(self):
        owner = "org.enginehub.linbus.tree.Example"
        entry = owner.replace(".", "/")
        self.files[entry + ".class"] = b"fixture"
        self.owners.append(owner)
        with self.assertRaisesRegex(ValueError, "adapter sources"):
            self.check()
        source = release.EXAMPLE / "bridge" / (entry + ".java")
        source.parent.mkdir(parents=True)
        source.touch()
        resource = "com/sk89q/worldedit/registry/items.json"
        file = release.EXAMPLE / "resources" / resource
        file.parent.mkdir(parents=True)
        file.write_bytes(b"{}")
        self.files[resource] = b"{}"
        self.check()
        file.write_bytes(b"[]")
        with self.assertRaisesRegex(ValueError, "Resource mismatch"):
            self.check()

    def test_relocated_owners_are_distinct(self):
        settings = self.package["metadata"]["fabric"]
        settings["java-relocated"] = [
            {"library": release.ADVENTURE, "packages": release.MAPPINGS}
        ]
        owner = "dev.rustfabric.worldedit.adventure.text.Component"
        entry = owner.replace(".", "/") + ".class"
        self.files[entry] = b"fixture"
        notice = release.ADVENTURE + ".txt"
        path = "META-INF/licenses/" + notice
        self.files[path] = (release.NOTICES / notice).read_bytes()
        with self.assertRaisesRegex(ValueError, "dependency class"):
            self.check()
        digest = hashlib.sha256(b"fixture").hexdigest()
        expected = hashlib.sha256(f"{entry}:{digest}".encode()).hexdigest()
        self.enterContext(patch.object(release, "ADVENTURE_DIGEST", expected))
        self.check()
        for key in (path, entry):
            with (
                self.subTest(key=key),
                patch.dict(self.files, {key: b"bad"}),
                self.assertRaises(ValueError),
            ):
                self.check()
        with (
            patch.dict(settings, {"java-bundled": ["obsolete"]}),
            self.assertRaises(ValueError),
        ):
            self.check()
        for name in ("com/google/gson/Gson.class", "org/example/Legacy.class"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.check(extra=name)
        self.owners.append(owner)
        with self.assertRaisesRegex(ValueError, "ownership"):
            self.check()


if __name__ == "__main__":
    unittest.main()
