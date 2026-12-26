"""Write exact command and completion inputs, including significant trailing spaces."""

COMMANDS = (
    "//schem  formats",
    "//schem   ls",
    '//schem "formats"',
    "//schem formats ",
    "//schem  fo",
    "//schem   fo",
    "//schem fo ",
    "//schem formats  ",
    "//schem   formatS",
    "//SCHEM formats",
    "//schem  FORMATS",
    "//schem   load",
    "//schem load ",
    '//schem load "🪓 woo',
    '//schem load "🪓 wool.schem"',
    '//schem load "🪓 wool"',
    '//schem  load  "🪓 woo',
    "//schem load '🪓 woo",
    "//schem load 🪓",
    '//schem load "🪓 wool.schem" ',
    '//schem "load" "🪓 wool.schem"',
    "//sel  cuboid",
    "//set  stone",
    "//set  st",
    "//set minecraft:Kelp",
    "//set mİnecraft:stone",
    "//set MINECRAFT:STONE",
    "//set ß",
    "//set SS",
    "//set ı",
    "//copy  -m  stone",
    "//copy  -m  'st",
)


def actions():
    yield "[arguments]"
    for command in COMMANDS:
        yield "complete " + command
        yield command


if __name__ == "__main__":
    print("\n".join(actions()))
