#!/usr/bin/env python3
# SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reproduce the example's optional legacy item and block tables from EngineHub source."""
import argparse
import hashlib
import json
import re
from pathlib import Path

SOURCE_COMMIT = "1139169747ba8c7ff164a0e1d4dd6556788eef63"
SOURCE = Path("worldedit-core/src/main/resources/com/sk89q/worldedit/world/registry/legacy.json")
SHA256 = "9c890c76ecf7b5a4e5f8ecf2826dea12299bba48c9b15e9cf8c41097856a0e0e"
OUTPUT = Path(__file__).resolve().parents[1] / "src" / "world" / "registry" / "legacy_items.rs"


def distinct(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate key in legacy mapper: {key}")
        result[key] = value
    return result


def rows(items, *, blocks=False):
    """LegacyMapper keys are a historical ID and four data bits, never a live raw ID."""
    identifier = r"minecraft:[a-z0-9_]+"
    if blocks:
        property_pair = r"[a-z0-9_]+=[a-z0-9_]+"
        identifier += rf"(?:\[{property_pair}(?:,{property_pair})*\])?"
    packed = {}
    for key, name in items.items():
        if not re.fullmatch(r"[0-9]+:[0-9]+", key):
            raise ValueError(f"malformed legacy item key: {key}")
        block, data = map(int, key.split(":"))
        if block > 4095 or data > 15:
            raise ValueError(f"out-of-range legacy item key: {key}")
        if not re.fullmatch(identifier, name):
            raise ValueError(f"invalid resource key: {name}")
        index = block << 4 | data
        if index in packed:
            raise ValueError(f"duplicate legacy item index: {key}")
        packed[index] = name
    return sorted(packed.items())


def modern_block(value):
    """Pinned 1.13.2 state upgrades used by LegacyMapper on the Fabric platform.

    Leave properties that did not exist on the input at the registry default.
    The old stone slab has the same name as a different slab in the live game.
    """
    name, bracket, properties = value.partition("[")
    if name == "minecraft:cauldron":
        if properties == "level=0]":
            return name
        name = "minecraft:water_cauldron"
    elif name == "minecraft:redstone_wire":
        properties = properties.replace("=none", "=side")
    elif name in {"minecraft:cobblestone_wall", "minecraft:mossy_cobblestone_wall"}:
        for side in ("north", "south", "east", "west"):
            properties = properties.replace(f"{side}=false", f"{side}=none")
    name = {
        "minecraft:sign": "minecraft:oak_sign",
        "minecraft:wall_sign": "minecraft:oak_wall_sign",
        "minecraft:stone_slab": "minecraft:smooth_stone_slab",
        "minecraft:grass": "minecraft:short_grass",
        "minecraft:grass_path": "minecraft:dirt_path",
    }.get(name, name)
    return name + bracket + properties


def aliases(blocks):
    """Project the first reverse lookup in LegacyMapper's HashMultimap.

    Each state in this release has at most two IDs. Guava stores the IDs
    in a four-bucket HashSet. First bucket wins, then JSON insertion order.
    """
    def bucket(identifier):
        code = 0
        for char in identifier:
            code = (31 * code + ord(char)) & 0xFFFFFFFF
        return (code ^ (code >> 16)) & 3

    names = {}
    for identifier, state in blocks.items():
        names.setdefault(modern_block(state), []).append(identifier)
    result = []
    for identifiers in names.values():
        if len(identifiers) > 2:
            raise ValueError("recheck LegacyMapper reverse iteration for the new release")
        if len(identifiers) == 2:
            _, alias = sorted(identifiers, key=bucket)
            number, data = map(int, alias.split(":"))
            result.append(number << 4 | data)
    return sorted(result)


def record(index, key):
    line = f'    ({index}, "{key}"),'
    if len(line) <= 67:
        return line + "\n"
    return f'    (\n        {index},\n        "{key}",\n    ),\n'


def generate(source: Path, table="items") -> str:
    raw = (source / SOURCE).read_bytes()
    if hashlib.sha256(raw).hexdigest() != SHA256:
        raise ValueError(f"expected {SOURCE} at EngineHub/WorldEdit commit {SOURCE_COMMIT}")
    data = json.loads(raw, object_pairs_hook=distinct)
    entries = rows(data[table], blocks=table == "blocks")
    other = ""
    if table == "blocks":
        entries = [(index, modern_block(key)) for index, key in entries]
        other = "\n// Forward-only aliases. Use the preferred ID in reverse lookups.\n"
        other += "pub(super) const ALIASES: &[u16] = &[\n"
        line = "   "
        for index in aliases(data[table]):
            token = f" {index},"
            if len(line + token) > 100:
                other += line + "\n"
                line = "   "
            line += token
        other += line + "\n];\n"
    records = "".join(record(index, key) for index, key in entries)
    return f"""// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
// Generated by scripts/generate_legacy_items.py from EngineHub/WorldEdit {SOURCE_COMMIT}.
// legacy.json SHA-256 {SHA256}
pub(super) const {table.upper()}: &[(u16, &str)] = &[
{records}];
{other}"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Pinned WorldEdit checkout")
    parser.add_argument("--check", action="store_true", help="Compare without writing")
    args = parser.parse_args()
    for table in ("items", "blocks"):
        output = OUTPUT.with_name(f"legacy_{table}.rs")
        rendered = generate(args.source, table).encode("utf-8")
        if args.check:
            if output.read_bytes() != rendered:
                parser.error(f"legacy {table} differ from the source projection")
        else:
            output.write_bytes(rendered)


if __name__ == "__main__":
    main()
