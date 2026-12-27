"""Generate small, observable direction edits for an isolated dedicated server."""

import argparse
import struct

CONTROL = "direction control"
POINT = ("//pos1 29,161,29", "//pos2 29,161,29")
CUBE = ("//pos1 26,160,26", "//pos2 28,162,28")
SEED = "/setblock 29 161 29 stone"
WORDS = (
    "east",
    "m",
    "ea",
    "eaST",
    "nor",
    "dow",
    "sw",
    "NoWE",
    "nwe",
    "norw",
    "nE",
    "sEas",
    "invalidDirection",
    "BAD",
    '""',
    "",
    "east,north",
    "e,b",
    "e,,w",
    "e,",
    "e, s",
    '"e, s"',
    "e,sw",
    "1,2,3",
    "^1,2,3",
    "forward",
    "me",
    None,
)


def neighbors(angle):
    # Step in Java float precision. A double nextafter would round back to angle.
    (bits,) = struct.unpack(">I", struct.pack(">f", angle))
    return tuple(
        struct.unpack(">f", struct.pack(">I", bits + delta))[0] for delta in (-1, 0, 1)
    )


YAWS = (
    0,
    *neighbors(22.5),
    *neighbors(-22.5),
    45,
    -45,
    90,
    *neighbors(67.5),
    *neighbors(-67.5),
    135,
    -135,
    157.5,
    -157.5,
    180,
    270,
)
PITCHES = (66, 67, *neighbors(67.5), 68, *neighbors(-67.5), -68)


def look(yaw, pitch):
    return f"/fixture-look {yaw} {pitch}"


LOOKS = {look(yaw, 0) for yaw in YAWS} | {look(0, pitch) for pitch in PITCHES}


def pair(command, word):
    # Preserve the difference between an omitted token and a trailing space.
    line = command if word is None else f"{command} {word}"
    yield f"complete {line}"
    yield line


def selection(word):
    for command in ("//shift 1", "//expand 1", "//contract 1"):
        yield from CUBE
        yield from pair(command, word)
        yield "//set stone"
        yield "//undo"


def clipboard(word):
    yield SEED
    yield from POINT
    for command in ("//move 1", "//stack 1"):
        yield from pair(command, word)
        yield "//undo"
    yield "//copy"
    yield from pair("//flip", word)
    yield "//paste"
    yield "//undo"


def placement(word):
    yield from pair("//placement world 1", word)
    yield "/item replace entity @s weapon.mainhand with minecraft:stick"
    yield from pair("/brush apply sphere 0 item dirt", word)


def console(word):
    yield "console //world world_minecraft:overworld"
    for command in (*POINT, f"//shift 1 {word}", "//set stone", "//undo", "//world"):
        yield f"console {command}"


def poses(angles):
    for number, (yaw, pitch) in enumerate(angles):
        yield f"[look {number}]"
        yield look(yaw, pitch)
        for word in ("me", "left", "right", "back"):
            yield from POINT
            yield from pair("//shift 1", word)
            yield "//set stone"
            yield "//undo"
        yield from clipboard("me")
        yield from pair("//placement world 1", "me")


MATRICES = {
    "selection": selection,
    "clipboard": clipboard,
    "placement": placement,
    "console": console,
}
SCOPES = (*MATRICES, "yaw", "pitch")


def script(scope):
    yield f"[{CONTROL}]"
    yield look(0, 0)
    yield from POINT
    yield "//shift 1 me"
    yield "//set stone"
    yield "//undo"
    if scope == "yaw":
        yield from poses((yaw, 0) for yaw in YAWS)
    elif scope == "pitch":
        yield from poses((0, pitch) for pitch in PITCHES)
    else:
        for number, word in enumerate(
            ("east", "me", "left") if scope == "console" else WORDS
        ):
            yield f"[{scope} {number}]"
            yield from MATRICES[scope](word)


def verify_control(rows):
    control = [row for row in rows if row["group"] == CONTROL]
    if [row["input"] for row in control] != [
        look(0, 0),
        *POINT,
        "//shift 1 me",
        "//set stone",
        "//undo",
    ]:
        raise ValueError("Incomplete direction control")
    before, placed, undone = (row["volume"] for row in control[-3:])
    if (
        placed["sample"] != ["29, 161, 30 minecraft:stone"]
        or undone["sample"] != ["29, 161, 30 minecraft:air"]
        or before["hash"] != undone["hash"]
    ):
        raise ValueError("Expected a one-block shift south and exact undo")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=SCOPES)
    print("\n".join(script(parser.parse_args().scope)))
