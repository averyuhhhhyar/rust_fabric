"""Generate paired strict and completion probes for the dedicated command dispatcher."""

GROUP = "parser ranges"


def probes():
    yield from (
        '//set "sto',
        "//set 'sto",
        "//replace stone d",
        "//replace  stone   d",
        "//replace 'stone' d",
        '//replace "stone" d',
        "//replace '' d",
        "//replace 'a b' d",
        "//replace '🪓' d",
        "//replace '🪓 x' d",
        "//replace 🪓 d",
        "//replace 🪓  d",
        "//replace stone\td",
        "//replace stone\u00a0d",
        "//replace stone ",
        "//replace  stone  ",
        "//replace 'a\\'b' d",
        '//replace "a\\"b" d',
        "//replace 'a\\🪓' d",
        "//replace 'a\\",
        "//replace '🪓'x d",
        '//replace "a\\\\b" d',
        "//copy -m 'sto",
        '//copy -m "sto\\',
        "//copy -- -m d",
        "//copy -m '🪓' -",
        "//copy  -m  stone -",
        '//copy -m "stone" -',
        "//set 'sto\\",
        "//set 'stone' ",
        '//set "stone"x',
        "//set '🪓\\q'",
        '//set "🪓\\🪓"',
    )
    # PlatformCommandManager strips one slash before scanning UTF-16 units.
    # Test boundaries both in the complete command and in a token-only window.
    opening = "//set '"
    for width in (510, 511, 512, 513):
        for start in (width, width - len(opening[1:])):
            for tail in ("🪓'", "\\🪓'", "\\'", "'x"):
                yield opening + "x" * start + tail
    for count in (62, 63, 64, 65):
        yield "//set " + "stone " * count + "'bad\\🪓'"


def actions():
    yield f"[{GROUP}]"
    yield "//pos1 31,160,30"
    yield "//pos2 31,160,30"
    for command in probes():
        yield "complete " + command
        yield command


def verify(rows):
    """Require known positive completions from the pinned reference."""
    expected = {
        '//set "sto': (6, 10, '"stone"'),
        "//replace stone d": (16, 17, "damaged_anvil"),
    }
    for row in rows:
        if row["record"] == "suggest" and row["input"] in expected:
            wanted = expected.pop(row["input"])
            if wanted not in {
                (s["from"], s["to"], s["text"]) for s in row["suggestions"]
            }:
                raise ValueError(f"Missing reference replacement for {row['input']}")
    if expected:
        raise ValueError("Missing reference completion controls")


if __name__ == "__main__":
    print("\n".join(actions()))
