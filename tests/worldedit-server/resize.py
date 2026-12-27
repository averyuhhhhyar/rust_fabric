"""Exercise resize commands against live noncuboid selections."""

CENTER = "32,160,32"
RADII = (CENTER, "36,163,34")
POLYGON = ("28,159,30", "36,159,30", "35,162,34", "30,161,33")
SHAPES = {
    "ellipsoid": ("Ellipsoid selector:", RADII),
    "cyl": ("Cylindrical selector:", (CENTER, "36,163,34", "36,157,34")),
    "sphere": ("Sphere selector:", (CENTER, "36,160,32")),
    "poly": ("2D polygon selector:", POLYGON),
    "convex": (
        "Convex polyhedral selector:",
        ("28,159,30", "36,159,30", "32,159,34", "32,163,32"),
    ),
}
OPERATIONS = (
    "//expand 1 east",
    "//expand 2 east",
    "//contract 4 east",
    "//expand 3 1 north",
    "//expand 2 1 up",
    "//contract 1 up",
    "//outset -v 1",
    "//inset -h 2",
    "//outset 1",
    "//inset 1",
    "//outset -vh 1",
    "//shift 1 east,up",
)
PARTIAL = ("//outset 1", "//expand 1 up,east", "//contract 2 up,north")
OBSERVE = ("//size", "//count air")
FOOTPRINT = ("//set stone", "//undo")


def groups():
    for shape in SHAPES:
        yield f"resize {shape}", shape, OPERATIONS
    # A rejected horizontal step can leave a vertical change in the selection.
    for index, command in enumerate(PARTIAL):
        yield f"resize partial {index}", "poly", (command,)


def script():
    for group, shape, commands in groups():
        yield f"[{group}]"
        yield f"//sel {shape}"
        _, points = SHAPES[shape]
        yield f"//pos1 {points[0]}"
        for point in points[1:]:
            yield f"//pos2 {point}"
        yield from OBSERVE
        yield from FOOTPRINT
        for command in commands:
            yield command
            yield from OBSERVE
        yield from FOOTPRINT
        if shape in ("ellipsoid", "sphere", "cyl"):
            yield "//pos2 36,164,35"
            yield from OBSERVE
            yield from FOOTPRINT
        # An expanded height can exceed the world bounds. No further block access.
        yield "//expand vert"
        yield "//size"


def verify(rows):
    """Require the stock selector and a real baseline edit for each shape."""
    for group, shape, _ in groups():
        part = [row for row in rows if row["group"] == group]
        prefix, points = SHAPES[shape]
        if not part or not any(
            m["text"].startswith(prefix) for m in part[0]["messages"]
        ):
            raise ValueError(f"Missing reference selector for {group}")
        start = 1 + len(points)
        control = part[start : start + 4]
        if [row["input"] for row in control] != [*OBSERVE, *FOOTPRINT]:
            raise ValueError(f"Incomplete reference control for {group}")
        _, counted, filled, undone = control
        changed = filled["volume"]["changed"]
        if (
            changed <= 0
            or not any(m["text"] == f"Counted: {changed}" for m in counted["messages"])
            or undone["volume"]["hash"] != counted["volume"]["hash"]
        ):
            raise ValueError(f"Expected a counted selection, fill and undo for {group}")


if __name__ == "__main__":
    print("\n".join(script()))
