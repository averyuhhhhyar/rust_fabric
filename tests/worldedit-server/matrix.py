"""Generate bounded player commands from the installed WorldEdit Piston catalog."""

import argparse
import hashlib
import json
from dataclasses import dataclass
from pathlib import Path

# Explicit values keep edit sizes small and avoid searches across the entire world.
VALUES = {
    "/calculate": "2+3*4",
    "/center": "glass",
    "/cone": "stone 2 3",
    "/contract": "1 east",
    "/count": "stone",
    "/curve": "stone 1",
    "/cyl": "stone 2 3",
    "/deform": "y=y",
    "/drain": "2",
    "/expand": "1 east",
    "/faces": "glass",
    "/feature": "rf_missing",
    "/fill": "stone 2 2",
    "/fillr": "stone 2 2",
    "/flora": "0",
    "/forest": "oak 0",
    "/generate": "stone x*x+y*y+z*z<=1",
    "/generatebiome": "desert x*x+y*y+z*z<=1",
    "/hcyl": "glass 2 3",
    "/hpyramid": "glass 2",
    "/hsphere": "glass 2",
    "/inset": "1",
    "/line": "glass 1",
    "/move": "1 east",
    "/outset": "1",
    "/overlay": "glass",
    "/pos": "30,160,30 32,162,32",
    "/pyramid": "stone 2",
    "/registry": "block_type stone",
    "/replace": "stone glass",
    "/replacebiome": "$minecraft:plains minecraft:desert",
    "/revolve": "2",
    "/rotate": "90",
    "/sel": "cuboid",
    "/set": "glass",
    "/setbiome": "desert",
    "/shift": "1 north",
    "/sphere": "stone 2",
    "/stack": "1 east",
    "/structure": "rf_missing",
    "/walls": "glass",
    "brush apply forest": "oak",
    "brush apply item": "stone",
    "brush apply set": "stone",
    "brush biome": "sphere 2 desert",
    "brush cylinder": "stone 2 2",
    "brush deform": "sphere 2",
    "brush feature": "sphere 2 0 oak",
    "brush forest": "sphere 2 0 oak",
    "brush heightmap": "rf_missing.png",
    "brush lower": "sphere 2",
    "brush paint forest": "oak",
    "brush paint item": "stone",
    "brush paint set": "stone",
    "brush raise": "sphere 2",
    "brush set": "sphere 2 stone",
    "brush snow": "sphere 2",
    "brush sphere": "stone 2",
    "brush splatter": "stone 2",
    "butcher": "2",
    "cs": "rf_missing.js",
    "extinguish": "2",
    "fixlava": "2",
    "fixwater": "2",
    "forestgen": "2 oak 0",
    "green": "2",
    "lrbuild": "stone glass",
    "material": "glass",
    "placement": "player",
    "pumpkins": "1",
    "range": "3",
    "remove": "items 2",
    "removeabove": "1 2",
    "removebelow": "1 2",
    "removenear": "stone 2",
    "replacenear": "2 stone glass",
    "restore": "rf_missing",
    "schematic delete": "rf_missing.schem",
    "schematic load": "rf_matrix.schem",
    "schematic save": "rf_matrix",
    "schematic share": "rf_missing.schem no_such_destination",
    "searchitem": "stone",
    "size": "2",
    "snapshot after": "2026-01-01",
    "snapshot before": "2026-01-01",
    "snapshot sel": "1",
    "snapshot use": "rf_missing",
    "snow": "2",
    "superpickaxe area": "2",
    "superpickaxe recursive": "2",
    "thaw": "2",
    "tool floodfill": "stone 2",
    "tool lrbuild": "stone glass",
    "tool repl": "glass",
    "tool tree": "oak",
    "up": "2",
    "worldedit tz": "UTC",
}
FLAG_ARGUMENTS = {
    "mask": "stone",
    "sourceMask": "stone",
    "selectorChoice": "cuboid",
    "page": "1",
    "snowBlockCount": "1",
    "height": "2",
    "beforeTime": "1d",
}
PREFIX = {"brush apply": "sphere 2", "brush paint": "sphere 2 20"}
SELECT = ["//pos1 30,160,30", "//pos2 34,162,34", "//set stone"]
CLIPBOARD = {
    "/paste",
    "/flip",
    "/rotate",
    "/revolve",
    "/size",
    "/distr",
    "brush clipboard",
    "schematic save",
    "schematic load",
}
UNSELECTED = {
    "/pos",
    "/pos1",
    "/pos2",
    "/hpos1",
    "/hpos2",
    "/fill",
    "/fillr",
    "/sphere",
    "/hsphere",
    "/cyl",
    "/hcyl",
    "/cone",
    "/pyramid",
    "/hpyramid",
}
USE_REGION = {
    "biomeinfo",
    "delchunks",
    "listchunks",
    "restore",
    "undo",
    "redo",
    "clearhistory",
} | CLIPBOARD
TOOL = {
    "cycler",
    "deltree",
    "farwand",
    "floodfill",
    "info",
    "lrbuild",
    "navwand",
    "none",
    "repl",
    "selwand",
    "tree",
}


@dataclass(frozen=True)
class Handler:
    key: str
    paths: list[str]
    permissions: list[str]
    flags: list[str]
    arguments: str


def handlers(entries, parent="", roots=None):
    for entry in entries:
        key = (parent + " " + entry["name"]).strip()
        paths = [
            prefix + label
            for prefix in roots or ["/"]
            for label in [entry["name"], *entry["aliases"]]
        ]
        parts = entry["parts"]
        nested = next((part for part in parts if "commands" in part), None)
        if nested:
            extension = (" " + PREFIX[key] if key in PREFIX else "") + " "
            yield from handlers(
                nested["commands"], key, [path + extension for path in paths]
            )
            if nested["required"]:
                continue
        flags = []
        for part in parts:
            if "flag" in part:
                value = "-" + part["flag"]
                if "argument" in part:
                    argument = part["argument"]
                    if argument not in FLAG_ARGUMENTS:
                        raise ValueError(f"No bounded example for {key} {value}")
                    value += " " + FLAG_ARGUMENTS[argument]
                flags.append(value)
        arguments = VALUES.get("tool " + key if key in TOOL else key, "")
        if not arguments and any(p["required"] for p in parts):
            raise ValueError(f"No bounded example for {key}")
        yield Handler(key, paths, entry["permissions"], flags, arguments)


def setup(key):
    commands = []
    if key in USE_REGION or (key.startswith("/") and key not in UNSELECTED):
        commands.extend(SELECT)
    if key in CLIPBOARD:
        commands.append("//copy")
    if key == "schematic load":
        commands.extend(["//schem save -f rf_matrix", "/clearclipboard"])
    if key == "redo":
        commands.append("//undo")
    if key in {"/hpos1", "/hpos2", "jumpto", "thru"}:
        commands.append("/setblock 32 161 36 stone")
    if key.startswith(("tool ", "brush ")) or key in TOOL:
        commands.append("/item replace entity @s weapon.mainhand with minecraft:stick")
    if key in {"size", "range", "material", "mask", "tracemask"}:
        commands.extend(
            [
                "/item replace entity @s weapon.mainhand with minecraft:stick",
                "/brush sphere stone 2",
            ]
        )
    return commands


def probe(scope, handler, path, flag=""):
    raw = " ".join(v for v in [path, flag, handler.arguments] if v)
    # Never upload an environment report. Exercise completion for this switch.
    if handler.key == "worldedit report" and flag == "-p":
        return "complete " + raw
    if scope == "guest":
        return "guest " + raw
    return raw


# These deprecated roots were removed. The corresponding /tool commands
# remain supported and must still be exercised, including all their aliases.
DEPRECATED = {
    "//fast",
    "//reorder",
    "/none",
    "/selwand",
    "//selwand",
    "/navwand",
    "//navwand",
    "/info",
    "/tree",
    "/repl",
    "/cycler",
    "/floodfill",
    "/flood",
    "/deltree",
    "/farwand",
    "/lrbuild",
    "//lrbuild",
}


# Omit whole handlers, including their aliases, flags and setup commands.
CORE_OMISSIONS = {
    ".s",
    "cs",
    "/regen",
    "/watchdog",
    "delchunks",
    "schematic delete",
    "schematic share",
    "worldedit report",
}


def plan(catalog, *, scope="full"):
    """Derive the exact scripts and expected probes from the original catalog bytes."""
    entries = json.loads(catalog)
    if not isinstance(entries, list):
        raise TypeError(
            "Expected a command array. Run --catalog without RUST_FABRIC_WE_HELP_METADATA"
        )
    commands = list(handlers(entries))
    paths = [path for command in commands for path in command.paths]
    if len(set(paths)) != len(paths) or not paths:
        raise ValueError("Duplicate command registration or empty catalog")
    removed = DEPRECATED.intersection(paths)
    if removed:
        kept = []
        for command in commands:
            affected = removed.intersection(command.paths)
            if not affected:
                kept.append(command)
            elif len(affected) != len(command.paths):
                raise ValueError(
                    f"Mixed supported and deprecated aliases for {command.key}"
                )
        if not kept:
            raise ValueError("No supported commands in the catalog")
        commands = kept
    scripts = {}
    result = {
        "catalog": hashlib.sha256(catalog).hexdigest(),
        "handlers": len(commands),
        "paths": len(paths) - len(removed),
        "suites": {},
        "deprecated": sorted(removed),
    }
    if scope == "core-edits":
        kept = [c for c in commands if c.key not in CORE_OMISSIONS]
        if not kept:
            raise ValueError("No commands remain in the requested scope")
        result["scope"] = scope
        result["omitted"] = sorted(c.key for c in commands if c.key in CORE_OMISSIONS)
        result["full"] = {
            "handlers": len(commands),
            "paths": len(paths),
            "flags": sum(len(c.flags) for c in commands),
        }
        commands = kept
        result["handlers"] = len(commands)
        result["paths"] = sum(len(c.paths) for c in commands)
    elif scope != "full":
        raise ValueError(f"Unknown matrix scope {scope!r}")

    for suite in ("alias", "guest", "flag"):
        lines = []
        cases = []
        for handler in commands:
            if suite == "flag" and not handler.flags:
                continue
            lines.append(f"[{suite} {handler.key}]")
            if suite != "guest":
                lines.extend(setup(handler.key))
            variants = [(path, "") for path in handler.paths]
            if suite == "flag":
                variants = [(handler.paths[0], flag) for flag in handler.flags]
            for path, flag in variants:
                line = probe(suite, handler, path, flag)
                lines.append(line)
                cases.append(
                    {
                        "line": len(lines),
                        "command": handler.key,
                        "path": path,
                        "flag": flag,
                        "permissions": handler.permissions,
                        "input": line,
                    }
                )
        script = ("\n".join(lines) + "\n").encode()
        scripts[suite] = script
        result["suites"][suite] = {
            "script": hashlib.sha256(script).hexdigest(),
            "expected": len(cases),
            "cases": cases,
        }
    return result, scripts


def generate(catalog, folder, *, scope="full"):
    source = catalog.read_bytes()
    result, scripts = plan(source, scope=scope)
    folder.mkdir(parents=True, exist_ok=False)
    (folder / "catalog.json").write_bytes(source)
    for suite, script in scripts.items():
        (folder / (suite + ".txt")).write_bytes(script)
    (folder / "coverage.json").write_text(json.dumps(result, indent=2) + "\n")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument(
        "--scope",
        choices=("full", "core-edits"),
        default="full",
        help="core-edits omits scripts, regeneration, watchdog, chunk deletion, schematic deletion and sharing, and environment reports",
    )
    args = parser.parse_args()
    result = generate(args.catalog, args.out, scope=args.scope)
    if "omitted" in result:
        print(f"Scope {result['scope']} omits {', '.join(result['omitted'])}")
    for key, suite in result["suites"].items():
        print(f"{key} {len(suite['cases'])} probes")


if __name__ == "__main__":
    main()
