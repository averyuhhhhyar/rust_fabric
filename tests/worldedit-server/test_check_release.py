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
            "metadata": {"fabric": {}},
        }
        self.metadata = {
            "id": "worldedit",
            "version": "test",
            "license": self.package["license"],
        }
        # Use a fixed adapter set so the selection controls are independent
        # of the current example's optional Java dependencies.
        example = self.jar.parent / "example"
        (example / "resources").mkdir(parents=True)
        (example / "Cargo.toml").touch()
        for name in ("LICENSE.txt", "NOTICE.txt"):
            (example / "resources" / name).write_bytes(
                (release.EXAMPLE / "resources" / name).read_bytes()
            )
        bridge = example / "bridge"
        adapter = bridge / "com/sk89q/worldedit/Example.java"
        adapter.parent.mkdir(parents=True)
        adapter.touch()
        self.enterContext(patch.object(release, "EXAMPLE", example))
        self.owners = [
            ".".join(source.relative_to(bridge).with_suffix("").parts)
            for source in (bridge / "com/sk89q").rglob("*.java")
        ] + ["dev.rustfabric.examples.worldedit.NativeBridge"]
        self.files = {
            "META-INF/MANIFEST.MF": b"Manifest-Version: 1.0\r\n\r\n",
            "fabric.mod.json": json.dumps(self.metadata).encode(),
            release.NATIVE: b"fixture",
            release.CHECKSUM: hashlib.sha256(b"fixture").digest(),
        }
        for path in ("LICENSE.txt", "NOTICE.txt"):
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
        }
        self.jar.with_suffix(".bindings.json").write_text(json.dumps(report))
        with patch.object(
            release.tomllib, "loads", return_value={"package": self.package}
        ):
            self.assertEqual(release.check(self.jar), digest)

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
        for field in ({"license": "other"}, {"jars": ["extra.jar"]}):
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

    def test_linbus_and_custom_style(self):
        api = "com/sk89q/worldedit/util/formatting/text/Component.class"
        tree = "org/enginehub/linbus/tree/LinTag.class"
        settings = self.package["metadata"]["fabric"]
        settings.update(
            {
                "java-sources": "bridge",
                "java-bundled": [release.LINBUS],
                "java-provided": ["gson"],
                "java-relocated": [
                    {
                        "library": release.KYORI,
                        "packages": release.MAPPINGS,
                        "gson": "custom-style",
                    }
                ],
            }
        )
        style = release.EXAMPLE / "bridge" / release.STYLE
        style.parent.mkdir(parents=True)
        style.with_suffix(".java").touch()
        self.owners.append(release.STYLE.removesuffix(".class").replace("/", "."))
        for name in (api, tree, release.STYLE):
            self.files[name] = b"fixture"
        for name in (release.KYORI, release.SERIALIZER, release.LINBUS):
            path = "linbus/NOTICE.txt" if name == release.LINBUS else name + ".txt"
            self.files[f"META-INF/licenses/{name}.txt"] = (
                release.NOTICES / path
            ).read_bytes()
        digest = hashlib.sha256(b"fixture").hexdigest()
        for pin, path in (("LINBUS_DIGEST", tree), ("SERIALIZER_DIGEST", api)):
            expected = hashlib.sha256(f"{path}:{digest}".encode()).hexdigest()
            self.enterContext(patch.object(release, pin, expected))
        self.check()
        for path in (
            tree,
            api,
            f"META-INF/licenses/{release.LINBUS}.txt",
            f"META-INF/licenses/{release.SERIALIZER}.txt",
        ):
            with (
                self.subTest(path=path),
                patch.dict(self.files, {path: b"bad"}),
                self.assertRaises(ValueError),
            ):
                self.check()
        with self.assertRaises(ValueError):
            self.check(extra="com/google/gson/Gson.class")
        with patch.dict(settings, {"java-provided": []}), self.assertRaises(ValueError):
            self.check()
        with patch.dict(self.files), self.assertRaises(ValueError):
            del self.files[release.STYLE]
            self.check()
        self.owners.pop()
        with self.assertRaises(ValueError):
            self.check()

    def test_relocated_owners_are_distinct(self):
        self.package["metadata"]["fabric"]["java-relocated"] = [
            {"library": release.KYORI, "packages": release.MAPPINGS}
        ]
        owner = "com.sk89q.worldedit.util.formatting.text.Component"
        entry = owner.replace(".", "/") + ".class"
        self.files[entry] = b"fixture"
        notice = release.KYORI + ".txt"
        path = "META-INF/licenses/" + notice
        folder = release.ROOT / "crates/cargo-fabric/src/bridge/relocated"
        self.files[path] = (folder / notice).read_bytes()
        with self.assertRaisesRegex(ValueError, "Kyori class set"):
            self.check()
        with patch.object(
            release, "KYORI_PATHS", hashlib.sha256(entry.encode()).hexdigest()
        ):
            self.check()
            with (
                patch.dict(self.files, {path: b"bad"}),
                self.assertRaisesRegex(ValueError, "Resource mismatch"),
            ):
                self.check()
            self.owners.append(owner)
            with self.assertRaisesRegex(ValueError, "ownership"):
                self.check()


if __name__ == "__main__":
    unittest.main()
