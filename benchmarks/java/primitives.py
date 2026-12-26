#!/usr/bin/env python3
"""Generate direct Java loops for all primitive collection shapes in the bridge audit."""
import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import subprocess
import sys

from jmh import instrumentation
import run

TYPES = ("Int", "Long")
SHAPES = {key + value: (key, value) for key in TYPES for value in (*TYPES, "Object", "Set", "List")}
BOX = {"Int": "Integer", "Long": "Long", "Object": "Row"}
ORDER = {"Int": "int", "Long": "long"}
KINDS = ("jdk", "fastutil", "eclipse")
ACCESS = ("linear", "uniform", "hot", "missing", "mixed")


@dataclass(frozen=True)
class Collection:
    key: str
    value: str

    @property
    def shape(self):
        return self.key + self.value

    @property
    def elements(self):
        return self.value in ("Set", "List")

    def type(self, variant):
        namespace = "org.eclipse.collections.impl"
        if self.elements:
            suffix = "Set" if self.value == "Set" else "List"
            if variant == "jdk":
                java = "HashSet" if suffix == "Set" else "ArrayList"
                return f"{java}<{BOX[self.key]}>"
            if variant == "fastutil":
                return self.key + ("OpenHashSet" if suffix == "Set" else "ArrayList")
            java = self.key + ("HashSet" if suffix == "Set" else "ArrayList")
            return f"{namespace}.{suffix.lower()}.mutable.primitive.{java}"
        if variant == "jdk":
            return f"HashMap<{BOX[self.key]}, {BOX[self.value]}>"
        generic = "<Row>" if self.value == "Object" else ""
        if variant == "fastutil":
            return f"{self.key}2{self.value}OpenHashMap{generic}"
        return f"{namespace}.map.mutable.primitive.{self.shape}HashMap{generic}"

    def build(self, variant):
        cls = self.type(variant)
        if variant == "jdk" and self.value != "List":
            ctor = "HashSet.newHashSet" if self.value == "Set" else "HashMap.newHashMap"
            exact = f"{ctor}(size)"
        else:
            exact = f"new {cls}(size)"
        init = f"{cls} map = sized ? {exact} : new {cls}();"
        fill = "map.add(ids[i])" if self.elements else "map.put(ids[i], values[i])"
        return f"""private {cls} build_{variant}(boolean sized) {{
        {init}
        for (int i = 0; i < size; ++i) {fill};
        return map;
    }}"""

    def query(self, variant):
        if self.value == "List":
            if variant == "fastutil":
                return f"{variant}.get{self.key}(key)"
            return f"{variant}.get(key)"
        if self.value == "Set":
            return f"({variant}.contains(key) ? 1 : 0)"
        if self.value == "Object":
            return f"code({variant}.get(key))"
        if variant == "jdk":
            zero = "0L" if self.value == "Long" else "0"
            return f"jdk.getOrDefault(key, {zero})"
        return f"{variant}.get(key)"

    def scan(self, variant):
        values = variant if self.elements else f"{variant}.values()"
        value = self.key if self.elements else self.value
        if variant == "jdk" or value == "Object":
            summed = "code(value)" if value == "Object" else "value"
            return f"for (var value : {values}) sum += {summed};"
        if variant == "fastutil":
            return f"var it = {values}.iterator(); while (it.hasNext()) sum += it.next{value}();"
        return f"var it = {values}.{ORDER[value]}Iterator(); while (it.hasNext()) sum += it.next();"

    def generate(self):
        key = ORDER[self.key]
        value = {"Object": "Row", **ORDER}.get(self.value)
        key_init = "raw" if self.key == "Int" else "packed(raw)"
        answer = {
            "Int": "index + 1",
            "Long": "1L << (index & 63)",
            "Object": "index + 1",
            "Set": "1",
            "List": "ids[index]",
        }[self.value]
        values = "" if self.elements else f"private final {value}[] values;"
        if value == "Row":
            write = "values[i] = new Row(i + 1);"
        elif value:
            write = "values[i] = " + answer.replace("index", "i") + ";"
        else:
            write = ""
        alloc = "" if self.elements else f"values = new {value}[size];"
        direct = self.value == "List"
        qtype = "int" if direct else key
        ordinal = "raw" if direct else "raw >>> 1"
        condition = "false" if direct else "(raw & 1) != 0"
        actual = "raw" if direct else key_init
        declarations, initializers, builders = [], [], []
        filters, validate, cycles, inserts, sizes = [], [], [], [], []
        for v in KINDS:
            declarations.append(f"private final {self.type(v)} {v};")
            initializers.append(f"{v} = build_{v}(false);")
            builders.append(self.build(v))
            sizes.append(f'footprint("{self.shape}/{v}", {v});')
            expr = self.query(v)
            validate.append(f"({expr}) != expected")
            filters.append(f"""new Variant("{v}", n -> {{
                long sum = 0;
                for ({qtype} key : query) sum += {expr};
                return sum;
            }})""")
            cycles.append(f"""new Variant("{v}", n -> {{
                long sum = 0;
                {self.scan(v)}
                return sum;
            }})""")
            for sized in ("false", "true"):
                label = v if sized == "false" else f"{v}-sized"
                inserts.append(f"""new Variant("{label}", n -> {{
                var map = build_{v}({sized});
                retain(map);
                return map.size();
            }})""")
        return f"""package rustfabric.bench;

import it.unimi.dsi.fastutil.ints.*;
import it.unimi.dsi.fastutil.longs.*;
import java.util.*;
import static rustfabric.bench.Meter.Variant;

final class {self.shape} extends PrimitiveCases {{
    private final {key}[] ids;
    private final {qtype}[] query = new {qtype}[SAMPLES];
    {values}
    {lines(declarations, 1)}

    {self.shape}(int size) {{
        super(size, "{self.shape}");
        ids = new {key}[size];
        {alloc}
        for (int i = 0; i < size; ++i) {{
            int raw = 2 * i;
            ids[i] = {key_init};
            {write}
        }}
        {lines(initializers, 2)}
        for (int i = 0; i < size * {1 if direct else 2}; ++i) check(i);
    }}

    {lines(builders, 1)}

    private {qtype} check(int raw) {{
        int index = {ordinal};
        {qtype} key = {actual};
        long expected = {condition} ? 0 : {answer};
        if ({" || ".join(validate)}) throw new AssertionError(name + " key " + key);
        return key;
    }}

    @Override void execute(String phase) throws Throwable {{
        if (phase.equals("footprint")) {{
            {lines(sizes, 3)}
        }} else if (phase.equals("build")) {{
            Meter.compare(name + "/build", 1, {", ".join(inserts)});
        }} else if (phase.equals("iteration")) {{
            Meter.compare(name + "/iteration", size, {", ".join(cycles)});
        }} else {{
            if ({str(direct).lower()} && (phase.equals("missing") || phase.equals("mixed"))) return;
            int[] raw = keys(phase, {str(direct).lower()});
            for (int i = 0; i < query.length; ++i) query[i] = check(raw[i]);
            Meter.compare(name + "/" + phase, query.length, {", ".join(filters)});
        }}
    }}
}}
"""


def lines(parts, depth):
    return ("\n" + "    " * depth).join(parts)


def sources(root, names):
    result = [run.SOURCE / "PrimitiveCases.java"]
    for name in names:
        path = root / (name + ".java")
        path.write_text(Collection(*SHAPES[name]).generate())
        result.append(path)
    return result


def footprint(paths, config, args):
    """JOL uses a separate, untimed JVM with no reflective attach."""
    out = config.out.resolve()
    jdk = run.managed_bin(config.offline)
    deps = run.locked_paths("registry", config.offline)
    classes = out / "footprint-classes"
    classes.mkdir()
    classpath = os.pathsep.join(map(str, [classes, *deps]))
    compiler = [str(jdk / "javac"), "-d", str(classes), "-cp", classpath,
                "-Xlint:all", "-Werror", "-proc:none", *map(str, paths)]
    elapsed = run.timed(compiler, out / "compile.log")
    launch = [str(jdk / "java"), "-cp", classpath, *instrumentation(out),
              "rustfabric.bench.GeneratedPrimitives", *args]
    run.timed(launch, out / "footprint.log")
    log = (out / "footprint.log").read_text()
    if "Unable to get Instrumentation" in log:
        raise ValueError("Expected JOL instrumentation")
    rows = []
    for line in log.splitlines():
        if line.startswith("FOOTPRINT "):
            _, size, name, objects, total = line.split()
            rows.append({"entries": int(size), "name": name, "objects": int(objects), "bytes": int(total)})
    expected = {f"{shape}/{kind}" for shape in config.shapes for kind in KINDS}
    if len(rows) != len(expected) or {r["name"] for r in rows} != expected:
        raise ValueError("Missing JOL rows")
    meta = {"java": run.output([jdk / "java", "--version"]), "inputs": {
        str(p): run.input_digest(p) for p in [*paths, *deps, run.LOCK]}, "compile_s": elapsed,
        "command": launch, "measurements": rows}
    (out / "footprint.json").write_text(json.dumps(meta, indent=2) + "\n")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--offline", action="store_true")
    p.add_argument("--size", type=int, default=2048, choices=[2048, 32768])
    p.add_argument("--shapes", choices=SHAPES, nargs="+", default=list(SHAPES))
    p.add_argument("--phases", choices=(*ACCESS, "build", "iteration"), nargs="+",
                   default=(*ACCESS, "build", "iteration"))
    p.add_argument("--profile", default="timing")
    p.add_argument("--forks", type=int, default=6)
    p.add_argument("--warmup", type=float, default=.5)
    p.add_argument("--seconds", type=float, default=.75)
    config = p.parse_args()
    if config.profile == "timing" and config.forks % 6:
        p.error("Use a multiple of six JVM forks")
    if len(set(config.shapes)) != len(config.shapes) or len(set(config.phases)) != len(config.phases):
        p.error("Duplicate shapes or phases")
    if set(config.phases) <= {"missing", "mixed"} and all(s.endswith("List") for s in config.shapes):
        p.error("List indices must be present")
    root = config.out / "sources"
    root.mkdir(parents=True)
    paths = sources(root, config.shapes)
    main = root / "GeneratedPrimitives.java"
    calls = [f"benchmark(new {key}(size), args);" for key in config.shapes]
    main.write_text(f"""package rustfabric.bench;

public final class GeneratedPrimitives {{
    private static void benchmark(PrimitiveCases fixture, String[] args) throws Throwable {{
        for (int i = 1; i < args.length; ++i) fixture.execute(args[i]);
    }}

    public static void main(String[] args) throws Throwable {{
        int size = Integer.parseInt(args[0]);
        {lines(calls, 2)}
    }}
}}
""")
    paths.append(main)
    if config.profile == "footprint":
        footprint([run.SOURCE / "Meter.java", *paths], config, [str(config.size), "footprint"])
        return
    command = [
        sys.executable, str(run.HERE / "run.py"), "--main", "rustfabric.bench.GeneratedPrimitives",
        "--out", str(config.out / "results"), "--forks", str(config.forks),
        "--profile", config.profile, "--group", "registry", "--warmup", str(config.warmup),
        "--seconds", str(config.seconds), *[word for path in paths for word in ("--source", str(path))],
    ]
    if config.offline:
        command.append("--offline")
    if config.profile == "timing":
        command.append("--balanced")
    subprocess.run([*command, "--", str(config.size), *config.phases], check=True)


if __name__ == "__main__":
    main()
