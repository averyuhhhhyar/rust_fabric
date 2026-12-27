"""Observe selection-relative clipboard origins through the dedicated dispatcher."""

import re

ANCHORS = ("min", "max", "pos1")
ROUND = {"cyl", "ellipsoid", "sphere"}
POLYGONS = {"poly", "polyextend"}
FIRST = (32, 160, 32)
# Pinned selector API after the same four input positions, without offsets.
POLYGON = ((28, 158, 31), (35, 163, 36), FIRST)
INITIAL = {
    "cyl": ((28, 158, 28), (36, 163, 36), FIRST),
    "ellipsoid": ((28, 157, 28), (36, 163, 36), FIRST),
    "sphere": ((27, 155, 27), (37, 165, 37), FIRST),
    "poly": POLYGON,
    "polyextend": POLYGON,
    "cuboid": ((32, 159, 32), (33, 160, 36), FIRST),
    "extend": ((28, 158, 31), (35, 163, 36), (28, 158, 31)),
    "convex": POLYGON,
}


def changes(shape, sequence):
    if sequence:
        yield "//shift 2 east,down"
        if shape != "convex":
            yield "//expand 2 up"
            yield "//contract 2 down"
            if shape not in POLYGONS:
                yield "//expand 2 east"
                yield "//pos2 36,161,33"
    else:
        yield "//shift 2 east"
        yield "//expand 2 up" if shape in POLYGONS else "//expand 2 east"
        if shape in ROUND:
            yield "//pos2 36,161,33"


def clipboard():
    for anchor in ANCHORS:
        yield f"//placement {anchor}"
        yield "//copy"
        yield "//size -c"


def script():
    for mode in ("sequence", "direct"):
        sequence = mode == "sequence"
        for shape in INITIAL:
            yield f"[origin {mode} {shape}]"
            yield f"//sel {shape}"
            yield "//pos1 32,160,32"
            yield "//pos2 35,163,31" if sequence else "//pos2 35,162,31"
            if sequence or shape in POLYGONS or shape == "convex":
                yield "//pos2 28,158,32"
                yield "//pos2 33,159,36"
            yield from clipboard()
            for command in changes(shape, sequence):
                yield command
                yield from clipboard()


def verify(rows):
    """A failed copy can leave a previous clipboard available to //size -c."""
    for index, row in enumerate(rows):
        if row["input"] != "//copy":
            continue
        if not any(
            re.fullmatch(r"[1-9][0-9]* blocks affected", m["text"])
            for m in row["messages"]
        ):
            raise ValueError(f"Missing reference clipboard update for {row['group']}")
        if (
            index + 1 >= len(rows)
            or rows[index + 1]["input"] != "//size -c"
            or not any(
                m["text"].startswith("Offset: (") for m in rows[index + 1]["messages"]
            )
        ):
            raise ValueError(f"Missing clipboard origin for {row['group']}")
    for shape, expected in INITIAL.items():
        actual = [
            m["text"]
            for row in rows
            if row["group"] == f"origin sequence {shape}"
            and row["input"] == "//size -c"
            for m in row["messages"]
            if m["text"].startswith("Offset: (")
        ]
        if actual[:3] != [f"Offset: {point}" for point in expected]:
            raise ValueError(f"Unexpected reference origin for {shape}")


if __name__ == "__main__":
    print("\n".join(script()))
