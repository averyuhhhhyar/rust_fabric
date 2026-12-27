"""Inventory JUnit, Jupiter dynamic tests and jqwik results without counting discovery errors as test cases."""

import hashlib
import json
import re
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter, defaultdict
from pathlib import Path
from urllib.parse import unquote, urlsplit

# Verified against the pinned source. A single source declaration may produce many test cases.
EXPECTED = {
    "worldedit-core": (177, 322),
    "worldedit-fabric": (6, 6),
    "worldedit-bukkit": (4, 4),
}
# SHA-256 of sorted (owner, method, kind) and (class, display name) tuples.
# Sorting removes parallel execution order. Repeated JUnit display names are
# intentional and included once per occurrence. Keep both digests pinned.
IDENTITIES = {
    "worldedit-core": (
        "d3269c23a8e5d9add42055c328794ed76c27fc83f447bd1f0ef7cc1aa464daad",
        "cb4c044bfc05c79c71bb4e77269889675fd73d89efd428fbd5aa9d1a711a94d7",
    ),
    "worldedit-fabric": (
        "7c0e479ade6b18086b187e1a4bf4623837ee9f47621bb3519a12155ad496124f",
        "d5dda825937bed8dc4d940f324593d5ff2c4bf402dfc214f9e0ef47e890b6503",
    ),
    "worldedit-bukkit": (
        "a2f735f31ee6bcf94dd7eb19449a4e5bb9acbbbb8aca5df45b2ae3d3a5f819d5",
        "094638c9d4026850a51bbe749753eb4994a78281a0d9a48eaa8c23297d1abc31",
    ),
}
DISABLED = (
    "com.sk89q.worldedit.extent.transform.BlockTransformExtentTest",
    "testTransform()",
)


def inventory(report):
    tests = []
    targets = defaultdict(set)
    for row in (report / "targets.tsv").read_text().splitlines():
        owner, method, kind, detail = row.split("\t")
        if kind == "test":
            tests.append({"class": owner, "method": method, "kind": detail})
        else:
            name, _, member = detail.partition("#")
            targets[name].add(member)
    return tests, {k: sorted(value - {""}) for k, value in sorted(targets.items())}


def results(folder):
    cases = []
    discovery = []
    missing = set()
    for path in sorted((folder / "xml").glob("TEST-*.xml")):
        suite = ET.parse(path).getroot()
        for test in suite.iter("testcase"):
            output = {
                "class": test.get("classname"),
                "name": test.get("name"),
                "seconds": float(test.get("time", 0)),
                "result": "passed",
            }
            if test.find("skipped") is not None:
                output["result"] = "skipped"
            for failure in [*test.findall("failure"), *test.findall("error")]:
                details = failure.text or ""
                output["result"] = "failed"
                output["error"] = (
                    failure.get("message", "").splitlines()[0][:400]
                    if failure.get("message")
                    else "no message"
                )
                missing.update(
                    re.findall(
                        r"(?:NoClassDefFoundError|ClassNotFoundException): ([\w.$/]+)",
                        details,
                    )
                )
                if (
                    "DiscoveryIssueException" in details
                    or "failed to discover tests" in details
                ):
                    output["result"] = "discovery"
            if output["result"] == "discovery":
                discovery.append(output)
            else:
                cases.append(output)
    return cases, discovery, sorted({s.replace("/", ".") for s in missing})


def origins(folder, artifact, test_classes, *, candidate=False):
    """Reject a classpath that could let stock code mask a missing Rust implementation."""
    allowed = {path.resolve() for path in test_classes}
    product = artifact.resolve() if artifact else None
    owned = set()
    if candidate:
        if product is None:
            raise ValueError("Missing candidate JAR")
        with zipfile.ZipFile(product) as jar:
            owned = {
                n[:-6].replace("/", ".") for n in jar.namelist() if n.endswith(".class")
            }
    # Keep the historical class inventory comparable with the Java controls.
    # Additional generated and compatibility owners still need provenance checks.

    loaded = set()
    for log in folder.glob("classes-*.log"):
        with log.open() as stream:
            for line in stream:
                marker = "[class,load] "
                if marker not in line or " source: file:" not in line:
                    continue
                name, _, uri = line.split(marker, 1)[1].strip().partition(" source: ")
                reported = name.startswith(("com.sk89q.", "dev.rustfabric."))
                if candidate and name.startswith("org.enginehub.piston."):
                    raise ValueError(
                        f"Unexpected Piston class on the candidate path: {name}"
                    )
                if candidate and name.startswith(
                    ("net.kyori.text.", "net.kyori.adventure.")
                ):
                    raise ValueError(f"Unrelocated text dependency {name}")
                protected = candidate and (
                    name in owned
                    or name.startswith(
                        (
                            "org.rustfabric.generated.",
                            "org.enginehub.linbus.",
                            "dev.rustfabric.worldedit.adventure.",
                        )
                    )
                )
                if not reported and not protected:
                    continue
                location = Path(unquote(urlsplit(uri).path)).resolve()
                if location in allowed and not protected:
                    continue
                if product is not None and location != product:
                    raise ValueError(f"{name} loaded from unexpected {location.name}")
                if reported:
                    loaded.add(name)
    return sorted(loaded)


def identities(declarations, cases):
    def fingerprint(rows):
        canonical = json.dumps(sorted(rows), separators=(",", ":"))
        return hashlib.sha256(canonical.encode("ascii")).hexdigest()

    return (
        fingerprint((r["class"], r["method"], r["kind"]) for r in declarations),
        fingerprint((r["class"], r["name"]) for r in cases),
    )


def inspect(module, folder, artifact, test_classes):
    declarations, targets = inventory(folder)
    cases, discovery, missing = results(folder)
    classes = origins(folder, artifact, [test_classes])
    counts = Counter(row["result"] for row in cases)
    expected_methods, expected_cases = EXPECTED[module]
    skipped = {(c["class"], c["name"]) for c in cases if c["result"] == "skipped"}
    issues = []
    if len(declarations) != expected_methods:
        issues.append("declaration count differs from pinned source")
    if len(cases) != expected_cases:
        issues.append("test case count differs from pinned source")
    actual = identities(declarations, cases)
    if actual != IDENTITIES[module]:
        issues.append("declaration or case identities differ from pinned source")
    allowed = {DISABLED} if module == "worldedit-core" else set()
    if skipped - allowed:
        issues.append("unexpected skipped tests")
    if allowed - skipped:
        issues.append("missing upstream disabled case")
    if discovery:
        issues.append("test discovery failed")
    if counts["failed"]:
        issues.append("failing test cases")
    if not classes:
        issues.append("no implementation classes observed")
    return {
        "identities": actual,
        "declarations": declarations,
        "counts": dict(counts),
        "cases": cases,
        "discovery": discovery,
        "missing": missing,
        "classes": classes,
        "issues": issues,
    }, targets
