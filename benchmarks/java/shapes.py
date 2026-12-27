#!/usr/bin/env python3
"""Measure compiled selector shapes under pinned hit rates and key densities."""
import argparse
import csv
import json
from pathlib import Path
import random
import subprocess
import sys
import zipfile

import run

COUNTS = (0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024)
RATES = (0, 1, 5, 10, 25, 50, 75, 90, 99, 100)
SHAPES = ("If", "Split", "Balanced", "Switch", "Binary", "Dense")
SEED = 260401


def keys(size, density):
    if density == "dense":
        return list(range(1, size + 1))
    return sorted(random.Random(SEED + size).sample(range(1, 16385), size))


def chain(pairs):
    rows = [f"if (id == {k}) return {ordinal};" for ordinal, k in pairs]
    return "\n".join([*rows, "return -1;"])


def tree(pairs):
    if len(pairs) <= 4:
        return chain(pairs)
    middle = len(pairs) // 2
    bound = pairs[middle][1]
    left, right = tree(pairs[:middle]), tree(pairs[middle:])
    return f"if (id < {bound}) {{\n{left}\n}} else {{\n{right}\n}}"


def split(pairs):
    parts = [pairs[i:i + 32] for i in range(0, len(pairs), 32)]
    branch, helpers = [], []
    for i, part in enumerate(parts):
        branch.append(f"if (id <= {part[-1][1]}) return group{i}(id);")
        helpers.append(f"static int group{i}(int id) {{\n{chain(part)}\n}}")
    return "\n".join([*branch, "return -1;"]), "\n".join(helpers)


def emit(name, values):
    entries = ", ".join(map(str, values))
    pairs = list(enumerate(values))
    extra = ""
    if name == "If":
        select = chain(pairs)
    elif name == "Split":
        select, extra = split(pairs)
    elif name == "Balanced":
        select = tree(pairs)
    elif name == "Switch":
        cases = "\n".join(f"case {k}: return {i};" for i, k in pairs)
        select = f"switch (id) {{\n{cases}\ndefault: return -1;\n}}"
    elif name == "Binary":
        extra = f"static final int[] keys = {{{entries}}};"
        select = "int pos = Arrays.binarySearch(keys, id);\nreturn pos >= 0 ? pos : -1;"
    elif name == "Dense":
        bound = values[-1] + 1 if values else 0
        extra = f"""static final int[] keys = new int[{bound}];
            static {{
                Arrays.fill(keys, -1);
                int[] ids = {{{entries}}};
                for (int i = 0; i < ids.length; ++i) keys[ids[i]] = i;
            }}"""
        select = "return id >= 0 && id < keys.length ? keys[id] : -1;"
    else:
        raise ValueError(name)
    return f"""static final class {name} {{
        {extra}
        static int select(int id) {{
            {select}
        }}
        static long batch(int[] queries) {{
            long sum = 0;
            for (int id : queries) sum += select(id);
            return sum;
        }}
    }}"""


def generate(size, density):
    values = keys(size, density)
    label = f"Selector{size}{density}"
    variants = ",\n".join(
        f'new Shapes.Variant("{name}", {name}::select, {name}::batch)'
        for name in SHAPES
    )
    nested = "\n".join(emit(name, values) for name in SHAPES)
    entries = ", ".join(map(str, values))
    return label, f"""package rustfabric.bench;

import java.util.Arrays;

final class {label} {{
    {nested}
    static void benchmark(int[] rates) throws Throwable {{
        Shapes.compare("{density}", new int[] {{{entries}}}, rates,
            {variants});
    }}
}}
"""


def unique(values):
    if len(set(values)) != len(values):
        raise ValueError("Duplicate parameters are not independent trials")
    return values


def audit(classes, sizes, path, java):
    archive = (path / "adapters.jar").resolve()
    indexed = {}
    with zipfile.ZipFile(archive, "x") as output:
        for row in sizes:
            owner = "rustfabric/bench/" + row["type"]
            indexed[owner] = row
            data = (classes / (owner + ".class")).read_bytes()
            output.writestr(zipfile.ZipInfo(owner + ".class"), data)
            row["class_bytes"] = len(data)
            row["methods"] = {}
    text = run.output([java, "-cp", classes.resolve(), "rustfabric.bench.Audit", archive])
    (path / "methods.tsv").write_text(text + "\n")
    for method in csv.DictReader(text.splitlines(), delimiter="\t"):
        owner = indexed[method["class"]]
        owner["methods"][method["method"]] = int(method["code"])
    for name, row in indexed.items():
        if "select" not in row["methods"] or "batch" not in row["methods"]:
            raise ValueError(f"Missing generated method on {name}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--offline", action="store_true")
    p.add_argument("--counts", type=int, choices=COUNTS, nargs="+", default=COUNTS)
    p.add_argument("--rates", type=int, choices=RATES, nargs="+", default=RATES)
    p.add_argument("--density", choices=("dense", "sparse"), nargs="+", default=("dense", "sparse"))
    p.add_argument("--profile", default="timing")
    p.add_argument("--forks", type=int, default=6)
    p.add_argument("--warmup", type=float, default=.5)
    p.add_argument("--seconds", type=float, default=.75)
    args = p.parse_args()
    if args.profile == "timing" and args.forks % len(SHAPES):
        p.error("Use a multiple of six JVM forks")
    if 0 in args.counts and 0 not in args.rates:
        p.error("Zero listener cases require a zero match rate")
    args.out.mkdir(parents=True, exist_ok=False)
    src = args.out / "sources"
    src.mkdir()
    sources = [run.SOURCE / "Shapes.java", run.SOURCE / "Audit.java"]
    calls, sizes = [], []
    for n in unique(args.counts):
        for density in unique(args.density):
            label, code = generate(n, density)
            source = src / f"{label}.java"
            source.write_text(code)
            sources.append(source)
            calls.append(f"{label}.benchmark(rates);")
            ids = keys(n, density)
            for name in SHAPES:
                ints = (ids[-1] + 1 if ids else 0) if name == "Dense" else n if name == "Binary" else 0
                sizes.append({"type": label + "$" + name, "table_bytes": ints * 4})
    driver = src / "GeneratedShapes.java"
    rates = ", ".join(map(str, unique(args.rates)))
    driver.write_text(f"""package rustfabric.bench;

public final class GeneratedShapes {{
    public static void main(String[] args) throws Throwable {{
        int[] rates = {{{rates}}};
        {' '.join(calls)}
    }}
}}
""")
    sources.append(driver)
    dest = args.out / "results"
    command = [
        sys.executable, str(run.HERE / "run.py"), "--main", "rustfabric.bench.GeneratedShapes",
        "--out", str(dest), "--forks", str(args.forks), "--profile", args.profile,
        "--warmup", str(args.warmup), "--seconds", str(args.seconds),
        *[word for path in sources for word in ("--source", str(path))],
    ]
    if args.offline:
        command.append("--offline")
    if args.profile == "timing":
        command.append("--balanced")
    subprocess.run(command, check=True)
    audit(dest / "classes", sizes, args.out, run.managed_bin(args.offline) / "java")
    (args.out / "sizes.json").write_text(json.dumps(sizes, indent=2) + "\n")


if __name__ == "__main__":
    main()
