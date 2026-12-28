"""Launch an isolated Fabric fixture with the requested WorldEdit JAR."""

import argparse
import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

import parser_ranges
from game_queue import launch_env, reservation, validate_host
from launch_log import run_game
from upstream import distribution
from upstream.distribution import digest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CACHE = ROOT / "target" / "worldedit-server"
RELEASE = "worldedit-mod-7.4.7-beta-01.jar"
URL = f"https://cdn.modrinth.com/data/1u6JkXh5/versions/Fgorsc3u/{RELEASE}"
REFERENCE = (
    "f7c8faf714137169540b0df4e81c8fa4b2220e8836de57649e4b50e6d308534b"
    "809f79225bacbf98685d1ca15997d0309d2a82c8c11cc064a7e0e2968a61bd3e"
)
CLIENTS = {"singleplayer", "multiplayer"}
DEDICATED = {"dedicated", "multiplayer"}
CLIENT_OPTIONS = """enableVsync:false
maxFps:260
pauseOnLostFocus:false
renderDistance:16
simulationDistance:12
overrideWidth:1920
overrideHeight:1080
"""
PROPERTIES = """server-ip=127.0.0.1
server-port=0
enable-status=false
enable-query=false
enable-rcon=false
online-mode=true
white-list=true
max-players=0
level-seed=1
level-type=minecraft:flat
generator-settings={"layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:dirt","height":2},{"block":"minecraft:grass_block","height":1}],"biome":"minecraft:plains","structures":{}}
pause-when-empty-seconds=-1
view-distance=16
simulation-distance=12
gamemode=survival
sync-chunk-writes=false
"""


def harness_id(*, shared_server=False):
    paths = [HERE / "fixture.gradle", ROOT / "java/build.gradle"]
    for folder in ["java", "resources", "catalog"]:
        paths.extend(sorted(p for p in (HERE / folder).rglob("*") if p.is_file()))
    if shared_server:
        paths.extend(
            [ROOT / "java/shared-server.gradle", ROOT / "versions/26.4.1-server.json"]
        )
    hashes = [digest(path) for path in paths]
    return hashlib.sha256("".join(hashes).encode()).hexdigest()


def download_reference(offline):
    jar = CACHE / RELEASE
    if not jar.is_file():
        if offline:
            raise SystemExit(
                "Supply a verified JAR with --stock PATH or run online once"
            )
        request = urllib.request.Request(
            URL, headers={"User-Agent": "rust-fabric-worldedit-tests/1.0"}
        )
        with tempfile.TemporaryDirectory(dir=CACHE) as temporary:
            staged = Path(temporary) / RELEASE
            with (
                urllib.request.urlopen(request, timeout=60) as source,
                staged.open("xb") as target,
            ):
                shutil.copyfileobj(source, target)
            if digest(staged, "sha512") != REFERENCE:
                raise SystemExit("Wrong SHA-512 for the downloaded WorldEdit release")
            staged.replace(jar)
    return jar


def cargo_environment(offline):
    # The cargo fabric alias forwards --offline to the CLI after cargo run
    # and its toolchain proxy have already started.
    env = os.environ.copy()
    if offline:
        env.update(CARGO_NET_OFFLINE="true", RUSTUP_AUTO_INSTALL="0")
    return env


def add_cli_option(parser):
    def executable(value):
        path = Path(value)
        if not path.is_absolute() or not path.is_file() or not os.access(path, os.X_OK):
            raise argparse.ArgumentTypeError(
                "expected an absolute path to an executable cargo-fabric"
            )
        return path

    parser.add_argument(
        "--cli",
        type=executable,
        help="Use a trusted prebuilt cargo-fabric from this checkout",
    )


def fabric_command(offline, cli):
    command = [cli or "cargo", "fabric"]
    if offline:
        command.append("--offline")
    return command


def tool_home(tool, offline, cli):
    value = subprocess.check_output(
        [*fabric_command(offline, cli), "doctor", "--print", tool + "-home"],
        cwd=ROOT,
        text=True,
        env=cargo_environment(offline),
    )
    return Path(value.strip()).resolve(strict=True)


def tools(offline, cli=None):
    return tool_home("java", offline, cli), tool_home("gradle", offline, cli)


def stage(args, folder):
    build = getattr(args, "source_build", None)
    source = build / distribution.ARTIFACT if build else args.jar or args.stock
    if source == "download":
        source = download_reference(args.offline)
    mod_id = "worldedit" if build or args.stock else "rustedit"
    jar = folder / "worldedit.jar"
    shutil.copyfile(source, jar)
    sha = digest(jar, "sha512")
    if build and sha != distribution.verify(build)["jar"]:
        raise SystemExit("Source build changed while staging the JAR")
    if args.stock and sha != REFERENCE:
        raise SystemExit("Wrong SHA-512 for WorldEdit 7.4.7-beta-01")
    with zipfile.ZipFile(jar) as archive:
        metadata = json.loads(archive.read("fabric.mod.json"))
        if metadata["id"] != mod_id:
            raise SystemExit(f"Expected the Fabric mod ID {mod_id}")
    return jar, sha, metadata["version"]


def shared_server_cache(directory, host):
    # TODO: Verify private directory ACLs on Windows and cache permissions and
    # installer behavior on macOS before exposing this Linux-only test path there.
    if sys.platform != "linux" or host not in {"dedicated", "gametest"}:
        raise ValueError(
            "--shared-server-cache requires a Linux dedicated server or GameTest"
        )
    if not directory.is_absolute() or directory.is_symlink() or not directory.is_dir():
        raise ValueError(
            "--shared-server-cache requires an absolute path ending in a real directory"
        )
    try:
        str(directory).encode("utf-8")
    except UnicodeEncodeError as error:
        raise ValueError("Choose a UTF-8 server cache path") from error
    cache = directory.resolve(strict=True)
    info = cache.stat()
    if info.st_uid != os.geteuid() or stat.S_IMODE(info.st_mode) != 0o700:
        raise ValueError("Choose a server cache you own with mode 0700")
    return cache


def server_cache_property(cache, game):
    profile = game.resolve()
    if cache.is_relative_to(profile) or profile.is_relative_to(cache):
        raise ValueError("Keep the shared cache separate from the game directory")
    return f"-PrustFabricSharedServer={cache}"


def launch(args, folder, java, gradle):
    stage_jar, sha, version = stage(args, folder)
    game = folder / "game"
    game.mkdir()
    script = game / "commands.txt"
    shutil.copyfile(args.commands, script)
    packets = os.environ.get("RUST_FABRIC_WE_SELECTION_PACKETS") == "1"
    commands = script_inputs(script, connected=args.host in CLIENTS, packets=packets)
    shutil.copyfile(script, args.out / "commands.txt")
    imported = None
    if args.schematic:
        name = "🪓 wool.schem" if args.unicode_schematic else "rf_external.schem"
        target = game / "config/worldedit/schematics" / name
        target.parent.mkdir(parents=True)
        shutil.copyfile(args.schematic, target)
        imported = digest(target)
    (game / "server.properties").write_text(PROPERTIES, encoding="ascii")
    command = [
        gradle / "bin/gradle",
        "-I",
        HERE / "fixture.gradle",
        "-p",
        ROOT / "java",
        "fabricClient" if args.host in CLIENTS else "fabricServer",
        "--console=plain",
        f"-PmodJar={stage_jar}",
        f"-PgameDir={game}",
        f"-PtestHost={args.host}",
        f"-PtestSources={HERE}",
    ]
    shared = args.shared_server_cache
    if shared is not None:
        try:
            command.append(server_cache_property(shared, game))
        except ValueError as error:
            raise SystemExit(str(error)) from error
    if args.host in CLIENTS:
        (game / "options.txt").write_text(CLIENT_OPTIONS, encoding="ascii")
    if args.host in DEDICATED:
        if not args.eula_accepted:
            raise SystemExit(
                "Dedicated runs require your explicit Minecraft EULA acceptance"
            )
        (game / "eula.txt").write_text("eula=true\n", encoding="ascii")
    if args.host != "dedicated":
        command.append("-PgameTest")
    if args.catalog:
        command.append("-PtestCatalog")
    if args.offline:
        command.append("--offline")
    plan = {
        "schema": 1,
        "host": args.host,
        "version": version,
        "jar": sha,
        "script": digest(script),
        "harness": harness_id(shared_server=shared is not None),
        "properties": digest(game / "server.properties"),
        "schematic": imported,
        "unicode_schematic": args.unicode_schematic,
    }
    if getattr(args, "source_build", None):
        plan["source_revision"] = distribution.REVISION
    if shared is not None:
        plan["shared_server_cache"] = True
    if packets:
        plan["selection_packets"] = True
    if args.host in CLIENTS:
        plan["client_options"] = digest(game / "options.txt")
    out = args.out
    (out / "plan.json").write_text(json.dumps(plan, indent=2) + "\n")
    log = out / "launch.log"
    try:
        with reservation(
            f"worldedit-{args.host}", client=args.host in CLIENTS
        ) as lease:
            env = launch_env(java, client=args.host in CLIENTS)
            status = run_game(
                command, game=game, cwd=ROOT, env=env, log=log, timeout=600, lease=lease
            )
    except (ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(f"Aborted game fixture. See {log}. {error}") from error
    finally:
        for file in [
            game / "trace.jsonl",
            game / "results.xml",
            game / "catalog.json",
            *sorted((game / "config/worldedit/schematics").glob("*.schem")),
        ]:
            if file.is_file() and not file.is_symlink():
                shutil.copyfile(file, out / file.name)
    text = log.read_text(encoding="utf-8", errors="replace")
    if status or text.count("RUST_FABRIC_WORLDEDIT_DONE") != 1:
        raise SystemExit(f"Fabric run failed. See {log}")
    if args.catalog and not (out / "catalog.json").is_file():
        raise SystemExit("Missing stock WorldEdit command catalog")
    if args.host in DEDICATED and "Starting Minecraft server on 127.0.0.1:" not in text:
        raise SystemExit("Missing loopback binding confirmation")
    trace = out / "trace.jsonl"
    # /worldedit report prints this random temporary installation path. Keep the
    # raw packet trace as evidence whenever it needs normalization.
    text = trace.read_text()
    root = json.dumps(str(game))[1:-1]
    if root in text:
        trace.rename(out / "trace.raw.jsonl")
        trace.write_text(text.replace(root, "<game>"))
    rows = list(map(json.loads, trace.read_text().splitlines()))
    expired = [row.get("input") for row in rows if row.get("outcome") == "timeout"]
    if expired or rows[-1].get("timeouts"):
        raise SystemExit(f"Timed out waiting for replies in {out}: {expired}")
    if (
        rows[0]["versions"].get("rustedit" if args.jar else "worldedit") != version
        or rows[-1].get("record") != "complete"
        or rows[-1].get("steps") != len(rows) - 2
        or len(rows) <= 2
        or [row["input"] for row in rows[1:-1]] != commands
    ):
        raise SystemExit("Incomplete run or wrong WorldEdit release")
    if args.stock or "source_revision" in plan:
        verify_reference(plan, rows[1:-1], out)
    (out / "complete.json").write_text(
        json.dumps(
            {
                "trace": digest(out / "trace.jsonl"),
                "plan": digest(out / "plan.json"),
                "files": {file.name: digest(file) for file in out.glob("*.schem")},
            }
        )
        + "\n"
    )
    print(f"{args.host} {version} produced {len(rows) - 2} observations under {out}")


def script_inputs(script, *, connected=False, packets=False):
    """Check the fixture syntax without interpreting WorldEdit's command text."""
    from directions import LOOKS

    commands = []
    grouped = False
    for number, line in enumerate(script.read_text(encoding="utf-8").splitlines(), 1):
        at = f"{script}:{number}"
        if connected and number == 1 and line != "[connected]":
            raise ValueError(f"{at} expected [connected] as the first line")
        if not line.strip() or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            if connected and grouped:
                raise ValueError(f"{at} connected scripts allow only one group")
            grouped = True
            continue
        if not grouped:
            raise ValueError(f"{at} expected a [group] before the first command")
        click = "/" not in line
        start = line.find("click " if click else "/")
        if start < 0 or (connected and start != 0):
            raise ValueError(f"{at} expected a command or click")
        prefix = line[:start].strip()
        complete = prefix == "complete" or prefix.startswith("complete ")
        actor = prefix[8:].strip() if complete else prefix
        if actor not in ("", "operator", "other", "guest", "console"):
            raise ValueError(f"{at} unknown actor {actor!r}")
        if actor == "console" and (complete or click):
            raise ValueError(f"{at} console supports commands only")
        if complete and click:
            raise ValueError(f"{at} clicks do not provide suggestions")
        command = line[start:]
        if command.startswith("/fixture-look") and (
            connected
            or complete
            or actor not in ("", "operator")
            or command not in LOOKS
        ):
            raise ValueError(
                f"{at} expected a known rotation for the dedicated operator"
            )
        if command.startswith(("/fixture-cui", "/fixture-reconnect")):
            if connected or complete or actor == "console" or not packets:
                raise ValueError(
                    f"{at} expected a dedicated player with packet capture"
                )
            if command not in {
                "/fixture-cui v|4",
                "/fixture-cui V|4",
                "/fixture-cui +v|4",
                "/fixture-cui v|bad",
                "/fixture-reconnect",
            }:
                raise ValueError(f"{at} unknown selection packet action")
        commands.append(command)
    if not commands:
        raise ValueError(f"{script} has no commands or clicks")
    return commands


def verify_overlapping_moves(rows):
    """Require both full moves to work before comparing the interrupted move."""
    east = [
        "30, 160, 30 minecraft:air",
        "31, 160, 30 minecraft:stone",
        "32, 160, 30 minecraft:glass",
    ]
    west = [
        "30, 160, 30 minecraft:stone",
        "31, 160, 30 minecraft:glass",
        "32, 160, 30 minecraft:air",
    ]
    moves = [i for i, row in enumerate(rows) if row["input"].startswith("//move ")]
    if len(moves) != 3:
        raise ValueError("Expected three overlapping moves")
    for i, forward, reverse in [(moves[0], east, west), (moves[1], west, east)]:
        before, moved, undone, redone = (row["volume"] for row in rows[i - 1 : i + 3])
        if (
            moved["sample"] != forward
            or undone["sample"] != reverse
            or redone["sample"] != forward
            or before["hash"] != undone["hash"]
            or moved["hash"] != redone["hash"]
        ):
            raise ValueError("Unexpected overlap or history after " + rows[i]["input"])
    # Compare the partial writes and their history against the actual Java run.
    limited = rows[moves[2]]
    if not any(
        "Max blocks changed in an operation reached (2)." == message["text"]
        for message in limited["messages"]
    ):
        raise ValueError("The reference did not reach the two-block limit")


def verify_reference(plan, rows, out):
    """Fail closed if the pinned reference never actually performed these edits."""
    from directions import CONTROL, verify_control

    def check(group, command, changed, text):
        for row in rows:
            if (row["group"], row["input"]) != (group, command):
                continue
            if row["volume"]["changed"] == changed and any(
                m["text"] == text for m in row["messages"]
            ):
                return row
        raise ValueError(f"Unexpected stock behavior for {group} {command}")

    if plan["host"] in CLIENTS and any(
        row["serverMessages"] != row["messages"] for row in rows
    ):
        raise ValueError(
            "The stock client did not receive the expected server feedback"
        )
    if rows[0]["group"] == parser_ranges.GROUP:
        parser_ranges.verify(rows)
    if plan["script"] == digest(HERE / "connected.txt"):
        wand = check(
            "connected",
            "//wand",
            0,
            "Left click: select pos #1; Right click: select pos #2",
        )
        if wand["items"]["0"]["id"] != "minecraft:wooden_axe":
            raise ValueError("The reference client did not receive the wand")
        check(
            "connected",
            "click left 31 160 34 north",
            0,
            "First position set to (31, 160, 34).",
        )
        check(
            "connected",
            "click right 33 161 34 north",
            0,
            "Second position set to (33, 161, 34) (6).",
        )
        check("connected", "//set glass", 6, "Operation completed (6 blocks affected).")
        check(
            "connected",
            "//schem save -f rf_client",
            0,
            "rf_client saved (overwriting previous file).",
        )
    elif any(row["group"] == CONTROL for row in rows):
        verify_control(rows)
    elif plan["script"] == digest(HERE / "move-overlap.txt"):
        verify_overlapping_moves(rows)
    elif plan["script"] == digest(HERE / "commands.txt"):
        denied = check(
            "permissions",
            "//pos1",
            0,
            "Unknown or incomplete command. See below for error",
        )
        if denied["actor"] != "guest":
            raise ValueError("Expected guest permission denial")
        check(
            "permissions", "//set stone", 8, "Operation completed (8 blocks affected)."
        )
        check("geometry", "//sphere gold_block 3", 179, "312 blocks have been created.")
        check("fill", "//fill stone 3", 37, "37 blocks have been filled.")
        saved = check("schematic", "//schem save rf_fixture", 0, "rf_fixture saved.")
        redo = check("schematic", "//redo", 75, "Redid 1 available edits.")
        if (
            saved["volume"]["hash"] != redo["volume"]["hash"]
            or not (out / "rf_fixture.schem").is_file()
        ):
            raise ValueError("Schematic round trip changed the selected volume")
    elif plan["script"] == digest(HERE / "edge-cases.txt"):
        check("calculate", "//calc 2+3*4", 0, "[2+3*4] = 14")
        check("quoting", '//set "st', 0, "Argument parsing failed: Unterminated quote")
        check(
            "wand",
            "click left 31 160 34 north",
            0,
            "First position set to (31, 160, 34).",
        )
        check(
            "wand",
            "click right 33 161 34 north",
            0,
            "Second position set to (33, 161, 34) (6).",
        )
        check("wand", "//set glass", 6, "Operation completed (6 blocks affected).")
        check(
            "bound stick",
            "click left 33 161 34 north",
            0,
            "First position set to (33, 161, 34).",
        )
        check("empty and mixed", "//count cave_air", 0, "Counted: 0")
        check("empty and mixed", "//count cave_air", 0, "Counted: 1")
        check("negative unloaded to local", "//count bedrock", 0, "Counted: 25")
        check(
            "positive unloaded to local",
            "//replace dirt glass",
            0,
            "50 blocks have been replaced.",
        )
        for group in ("negative unloaded to local", "positive unloaded to local"):
            check(group, "//paste", 100, "100 blocks affected")
    elif plan["script"] == digest(HERE / "paging.txt"):
        first, changed, checked, restored = rows[:4]
        if (
            first["volume"] != restored["volume"]
            or first["volume"]["biomes"] == changed["volume"]["biomes"]
            or checked["volume"]["biomes"] != changed["volume"]["biomes"]
        ):
            raise ValueError("Biome change or restoration failed between groups")
        check(
            "biome reset initial",
            "/execute if biome 30 160 30 minecraft:desert",
            0,
            "Test passed",
        )
        for command, page, links in (
            ("/biomelist", "Page 1 of 9 >>>", [2]),
            ("/biomelist -p 2", "<<< Page 2 of 9 >>>", [1, 3]),
            ("//distr", "Page 1 of 2", []),
            ("//distr -p 2", "Page 2 of 2", []),
        ):
            (row,) = (r for r in rows if r["input"] == command)
            (message,) = row["messages"]
            targets = [
                span["style"]["click_event"]["command"]
                for span in message["spans"]
                if ">>>" in span["text"] or "<<<" in span["text"]
            ]
            if (
                row["actor"] != "console"
                or message["text"].splitlines()[-1].strip(" -") != page
                or targets != [f"/biomelist -p {n}" for n in links]
                or (not links and len(row["volume"]["blocks"]) != 23)
            ):
                raise ValueError(f"Unexpected stock console pagination for {command}")
        check(
            "console pagination",
            "//distr -p 3",
            0,
            "An error occurred: Invalid page number",
        )
    elif rows[0]["group"] == "origin sequence cyl":
        from placement_origins import verify

        verify(rows)
    elif plan["script"] == digest(HERE / "placement.txt"):
        check(
            "player placement",
            "//placement here 1 1,0,-1",
            0,
            "Now placing at (33, 160, 31).",
        )
        check(
            "player placement", "//sphere glass 1", 19, "56 blocks have been created."
        )
        unable = check(
            "console placement",
            "//placement player",
            0,
            "Cannot toggle placing in this context.",
        )
        if unable["actor"] != "console" or unable["position"] or unable["items"]:
            raise ValueError("Unexpected console actor state")
        check(
            "bounded arithmetic",
            "//placement world 2 2147483647,0,0",
            0,
            "Now placing at (-2, 0, 0).",
        )
    elif rows[0]["group"] == "resize ellipsoid":
        from resize import verify

        verify(rows)
    elif plan["script"] == digest(HERE / "navigation.txt"):
        check("up blocked", "/up 1", 0, "You would hit something above you.")
        for command, message, y in (
            ("/ascend", "Ascended 1 levels.", 164),
            ("/desc 2", "Descended 2 levels.", 160),
            ("/ascend 0", "Ascended 3 levels.", 172),
            ("/descend -1", "Descended 4 levels.", -60),
        ):
            result = check("ascending levels", command, 0, message)
            if result["position"] != [32.5, y, 32.5]:
                raise ValueError(f"Wrong destination after {command}")
        check(
            "aim and selection",
            "//hpos2",
            0,
            "Second position set to (32, 161, 37) (2).",
        )
    elif plan["script"] == digest(HERE / "interop.txt"):
        check("import", "//paste", 75, "75 blocks affected")
        check("import", "//schem save rf_roundtrip", 0, "rf_roundtrip saved.")


def temporary_parent():
    parent = Path(os.environ.get("RUST_FABRIC_TEST_ROOT", CACHE))
    if not parent.is_absolute() or not parent.is_dir():
        raise ValueError("RUST_FABRIC_TEST_ROOT must be an existing absolute directory")
    return parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    choice = parser.add_mutually_exclusive_group(required=True)
    choice.add_argument(
        "--stock",
        nargs="?",
        const="download",
        metavar="REFERENCE_JAR",
        help="Use the pinned release, downloading it when no path is supplied",
    )
    choice.add_argument(
        "--source-build",
        type=Path,
        metavar="DIR",
        help="Use the local Fabric distribution produced by upstream.py --build-reference",
    )
    choice.add_argument("--jar", type=Path, help="Use this candidate Fabric JAR")
    parser.add_argument(
        "--out",
        type=Path,
        required=True,
        help="New directory for logs and observations",
    )
    parser.add_argument(
        "--host",
        choices=["gametest", "dedicated", "singleplayer", "multiplayer"],
        default="gametest",
    )
    parser.add_argument("--commands", type=Path)
    parser.add_argument(
        "--catalog",
        action="store_true",
        help="Capture Piston metadata from the stock GameTest",
    )
    parser.add_argument(
        "--schematic", type=Path, help="Import a fixture as rf_external.schem"
    )
    parser.add_argument(
        "--unicode-schematic",
        action="store_true",
        help="Use the Unicode filename rejection fixture for --schematic",
    )
    parser.add_argument(
        "--eula-accepted",
        action="store_true",
        help="I accept https://aka.ms/MinecraftEULA for this local dedicated test",
    )
    parser.add_argument(
        "--shared-server-cache",
        type=Path,
        metavar="PATH",
        help="Reuse verified server libraries in a private 0700 directory for Linux server tests",
    )
    parser.add_argument("--offline", action="store_true")
    parser.add_argument(
        "--keep-game",
        action="store_true",
        help="Retain the disposable test installation",
    )
    args = parser.parse_args()
    if args.unicode_schematic and not args.schematic:
        parser.error("--unicode-schematic requires --schematic")
    if args.catalog and (
        not (args.stock or args.source_build) or args.host != "gametest"
    ):
        parser.error(
            "--catalog requires --stock or --source-build and the gametest host"
        )
    # The installer can download files in a fresh profile even with Gradle offline.
    # TODO: Require the cache on Windows and macOS once equivalent installer
    # and private directory checks are available. Only Linux has them today.
    if (
        sys.platform == "linux"
        and args.offline
        and args.host not in CLIENTS
        and args.shared_server_cache is None
    ):
        parser.error("Use --shared-server-cache PATH for offline server tests")
    if args.commands is None:
        args.commands = HERE / (
            "connected.txt" if args.host in CLIENTS else "commands.txt"
        )
    packets = os.environ.get("RUST_FABRIC_WE_SELECTION_PACKETS") == "1"
    if packets and args.host != "dedicated":
        parser.error("RUST_FABRIC_WE_SELECTION_PACKETS=1 requires --host dedicated")
    if not packets and digest(args.commands) in {
        digest(HERE / name)
        for name in ("drawsel.txt", "cui-protocol.txt", "cui-shapes.txt")
    }:
        parser.error(
            f"{args.commands.name} requires RUST_FABRIC_WE_SELECTION_PACKETS=1"
        )
    if args.host != "dedicated" and digest(args.commands) in {
        digest(HERE / name) for name in ("edge-cases.txt", "placement.txt")
    }:
        parser.error(
            f"--commands {args.commands.name} requires the dedicated superflat server"
        )
    if args.host in DEDICATED and not args.eula_accepted:
        parser.error(
            "Read https://aka.ms/MinecraftEULA and pass --eula-accepted only if you accept it"
        )
    try:
        validate_host(client=args.host in CLIENTS)
        if args.shared_server_cache is not None:
            args.shared_server_cache = shared_server_cache(
                args.shared_server_cache, args.host
            )
        script_inputs(args.commands, connected=args.host in CLIENTS, packets=packets)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    java, gradle = tools(args.offline, args.cli)
    CACHE.mkdir(parents=True, exist_ok=True)
    if not args.keep_game:
        try:
            parent = temporary_parent()
        except ValueError as error:
            parser.error(error)
    args.out.mkdir(parents=True, exist_ok=False)
    if args.keep_game:
        folder = args.out.resolve() / "installation"
        folder.mkdir()
        launch(args, folder, java, gradle)
    else:
        with tempfile.TemporaryDirectory(dir=parent) as temp:
            launch(args, Path(temp), java, gradle)


if __name__ == "__main__":
    main()
