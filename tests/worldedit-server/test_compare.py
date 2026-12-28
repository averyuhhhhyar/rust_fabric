"""Exercise the failure paths without a game installation."""

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from compare import compare, compatible, load
from language import COMMANDS, actions
from run import (
    CACHE,
    HERE,
    REFERENCE,
    digest,
    harness_id,
    script_inputs,
    server_cache_property,
    shared_server_cache,
    temporary_parent,
    verify_overlapping_moves,
)


def observation():
    return {
        "record": "command",
        "group": "basic",
        "actor": "operator",
        "step": 1,
        "input": "//set stone",
        "outcome": "synchronous",
        "messages": [
            {
                "text": "1 block",
                "overlay": False,
                "spans": [{"text": "1 block", "rgb": "ff55ff"}],
            }
        ],
        "volume": {"changed": 1, "hash": "one", "blockEntities": {}},
        "position": [32.5, 160.0, 32.5],
        "items": {},
        "suggestions": [],
    }


class Comparison(unittest.TestCase):
    def test_connected_and_dedicated_overlap_script_checks_real_state_transitions(self):
        path = HERE / "move-overlap.txt"
        commands = script_inputs(path, connected=True)
        self.assertEqual(commands, script_inputs(path))
        rows = [{"input": cmd, "messages": []} for cmd in commands]

        def state(names):
            return {
                "hash": names,
                "sample": [
                    f"{x}, 160, 30 minecraft:{name}" for x, name in enumerate(names, 30)
                ],
            }

        before = state(("stone", "glass", "air"))
        after = state(("air", "stone", "glass"))
        moves = [i for i, cmd in enumerate(commands) if cmd.startswith("//move ")]
        for index, a, b in [(moves[0], before, after), (moves[1], after, before)]:
            self.assertEqual(commands[index + 1 : index + 3], ["//undo", "//redo"])
            for row, volume in zip(
                rows[index - 1 : index + 3], [a, b, a, b], strict=True
            ):
                row["volume"] = volume.copy()
        limited = moves[2]
        self.assertEqual(
            commands[limited - 1 :],
            ["//limit 2", "//move 1 east", "//limit", "//undo", "//redo"],
        )
        with self.assertRaisesRegex(ValueError, "limit"):
            verify_overlapping_moves(rows)
        rows[limited]["messages"] = [
            {"text": "Max blocks changed in an operation reached (2)."}
        ]
        verify_overlapping_moves(rows)
        for index in moves[:2]:
            for offset in range(3):
                for key in ("hash", "sample"):
                    with (
                        self.subTest(index=index, offset=offset, key=key),
                        patch.dict(rows[index + offset]["volume"], {key: None}),
                        self.assertRaisesRegex(ValueError, "overlap"),
                    ):
                        verify_overlapping_moves(rows)

    def test_only_existing_absolute_scratch_parents_are_accepted(self):
        with tempfile.TemporaryDirectory() as tmp:
            with patch.dict("os.environ", RUST_FABRIC_TEST_ROOT=tmp):
                self.assertEqual(temporary_parent(), Path(tmp))
            for invalid in ("", ".", str(Path(tmp) / "absent")):
                with (
                    self.subTest(parent=invalid),
                    patch.dict("os.environ", RUST_FABRIC_TEST_ROOT=invalid),
                    self.assertRaises(ValueError),
                ):
                    temporary_parent()

    @unittest.skipUnless(sys.platform == "linux", "Linux server cache")
    def test_server_cache_requires_private_directory_and_dedicated_host(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            cache = root / "shared cache"
            cache.mkdir(mode=0o700)
            self.assertEqual(shared_server_cache(cache, "dedicated"), cache)
            self.assertEqual(shared_server_cache(cache, "gametest"), cache)
            for host in ("singleplayer", "multiplayer"):
                with self.subTest(host=host), self.assertRaises(ValueError):
                    shared_server_cache(cache, host)
            game = root / "game"
            game.mkdir()
            self.assertEqual(
                server_cache_property(cache, game), f"-PrustFabricSharedServer={cache}"
            )
            link = root / "link"
            link.symlink_to(cache, target_is_directory=True)
            with self.assertRaises(ValueError):
                shared_server_cache(link, "dedicated")
            for invalid in [cache, root, link, cache / "game"]:
                with self.subTest(game=invalid), self.assertRaises(ValueError):
                    server_cache_property(cache, invalid)
            regular = root / "file"
            regular.touch()
            for invalid in [regular, root / "missing", Path("relative")]:
                with self.subTest(directory=invalid), self.assertRaises(ValueError):
                    shared_server_cache(invalid, "dedicated")
            with (
                patch("run.os.geteuid", return_value=-1),
                self.assertRaises(ValueError),
            ):
                shared_server_cache(cache, "dedicated")
            cache.chmod(0o755)
            with self.assertRaises(ValueError):
                shared_server_cache(cache, "dedicated")

    def test_server_cache_inputs_only_change_opted_in_harness(self):
        with tempfile.TemporaryDirectory() as tmp, patch("run.ROOT", Path(tmp)):
            build = Path(tmp) / "java" / "build.gradle"
            build.parent.mkdir()
            build.touch()
            baseline = harness_id()
            shared = build.with_name("shared-server.gradle")
            manifest = Path(tmp) / "versions" / "26.4.1-server.json"
            manifest.parent.mkdir()
            shared.write_text("launcher")
            manifest.write_text("pins")
            first = harness_id(shared_server=True)
            self.assertNotEqual(baseline, first)
            for path in (manifest, shared):
                before = harness_id(shared_server=True)
                path.write_text("changed")
                self.assertNotEqual(before, harness_id(shared_server=True))
                self.assertEqual(harness_id(), baseline)

    def test_literal_click_commands_and_quoted_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "commands.txt"
            script.write_text(
                "[clicks]\n# ignore\nother click left -1 43 0\n"
                'guest click right 5 6 -7 north\n//set "st\n'
                "complete guest //set minecraft:oak_log[\n"
                "other //calc 5 / 0\n"
            )
            self.assertEqual(
                script_inputs(script),
                [
                    "click left -1 43 0",
                    "click right 5 6 -7 north",
                    '//set "st',
                    "//set minecraft:oak_log[",
                    "//calc 5 / 0",
                ],
            )

    def test_invalid_fixture_prefixes_fail_before_running_minecraft(self):
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "commands.txt"
            for bad in [
                "complete console //set oak_log[axis=",
                "console click left 31 160 34 north",
                "complete guest click left 31 160 34",
                "nobody //set stone",
                "missing action",
            ]:
                script.write_text(f"[probe]\n{bad}\n")
                with (
                    self.subTest(bad),
                    self.assertRaisesRegex(ValueError, "commands.txt:2"),
                ):
                    script_inputs(script)
            script.write_text("[probe]\nconsole //pos\n")
            self.assertEqual(script_inputs(script), ["//pos"])

    def test_connected_script_supports_exactly_one_player(self):
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "commands.txt"
            for body in [
                "[other]\n//set stone",
                "[connected]\nguest //wand",
                "[connected]\n//wand\n[next]\n//sel",
                "[connected]\ncomplete //set",
                "[connected]",
            ]:
                script.write_text(body)
                with self.subTest(body), self.assertRaises(ValueError):
                    script_inputs(script, connected=True)
            script.write_text("[connected]\n//set stone\nclick left 1 2 3\n")
            self.assertEqual(
                script_inputs(script, connected=True),
                ["//set stone", "click left 1 2 3"],
            )

    def test_console_rows_cannot_match_player_rows(self):
        console = dict(observation(), actor="console", position=[])
        with self.assertRaisesRegex(ValueError, "Unexpected script order"):
            compare([console], [observation()])

    def test_fixture_packets_require_a_dedicated_player(self):
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "commands.txt"
            for command in (
                "console /fixture-cui v|4",
                "complete /fixture-cui v|4",
                "/fixture-cui v|-1",
                "/fixture-cui v|4 extra",
                "/fixture-reconnect other",
            ):
                script.write_text(f"[peer]\n{command}\n", encoding="utf-8")
                with self.subTest(command), self.assertRaises(ValueError):
                    script_inputs(script, packets=True)
            for command in ("/fixture-cui v|4", "/fixture-reconnect"):
                script.write_text(f"[connected]\n{command}\n", encoding="utf-8")
                with self.assertRaises(ValueError):
                    script_inputs(script)
                with self.assertRaises(ValueError):
                    script_inputs(script, packets=True, connected=True)
                self.assertEqual(script_inputs(script, packets=True), [command])

    def test_exact_command_spacing_and_unicode(self):
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "commands.txt"
            script.write_text("\n".join(actions()) + "\n", encoding="utf-8")
            inputs = script_inputs(script)
        self.assertEqual(len(inputs), 64)
        self.assertEqual(inputs[::2], inputs[1::2])
        self.assertEqual(tuple(inputs[::2]), COMMANDS)
        self.assertIn("//schem formats  ", inputs)
        self.assertIn('//schem load "🪓 woo', inputs)
        self.assertTrue(all("\t" not in text for text in inputs))

    def test_escaped_surrogates_in_messages_remain_distinct(self):
        def error(text):
            row = observation()
            row["messages"][0]["text"] = text
            row["messages"][0]["spans"][0]["text"] = text
            return row

        stock = error(json.loads(r'"\ud83d"'))
        self.assertEqual(compare([stock], [error("\ud83d")])["matching"], 1)
        for other in ["😀", "\ude00", "\ufffd", "?"]:
            with self.subTest(other=other):
                report = compare([stock], [error(other)])
                self.assertEqual(report["counts"], {"messages": 1})
                self.assertIn(r"\ud83d", json.dumps(report))

    def test_click_rows_must_match_the_action_and_actor(self):
        left = dict(observation(), record="click", input="click left 31 160 34 north")
        for changed in [
            dict(left, record="command"),
            dict(left, actor="guest"),
            dict(left, input="click right 31 160 34 north"),
        ]:
            with self.assertRaisesRegex(ValueError, "script order"):
                compare([left], [changed])

    def test_client_and_server_feedback_compared_independently(self):
        left = dict(observation(), serverMessages=observation()["messages"])
        changed_server = dict(left, serverMessages=[])
        changed_client = dict(left, messages=[])
        self.assertEqual(
            compare([left], [changed_server])["counts"], {"serverMessages": 1}
        )
        self.assertEqual(compare([left], [changed_client])["counts"], {"messages": 1})

    def test_block_packets_preserve_order_and_all_recipients(self):
        clear = {
            "recipient": "operator1",
            "dimension": "minecraft:overworld",
            "position": "32, 163, 20",
            "type": "minecraft:gold_block",
            "tag": "",
        }
        marker = dict(clear, position="32, 164, 20", type="minecraft:structure_block")
        data = dict(marker, tag='{mode:"SAVE",sizeX:2}')
        packets = [clear, marker, data]
        left = dict(observation(), updates=packets)
        self.assertEqual(compare([left], [left])["matching"], 1)
        for changed in [
            [marker, data],
            [clear, data, marker],
            [clear, marker, dict(data, tag='{mode:"SAVE",sizeX:3}')],
            [clear, marker, dict(data, recipient="other1")],
            [clear, marker, dict(data, dimension="minecraft:the_nether")],
            [*packets, dict(marker, recipient="guest1")],
            None,
        ]:
            with self.subTest(changed=changed):
                got = dict(left, updates=changed)
                self.assertEqual(compare([left], [got])["counts"], {"updates": 1})

    def test_cui_packets_compare_payload_and_recipient(self):
        packet = {
            "recipient": "operator1",
            "dimension": "minecraft:overworld",
            "type": "worldedit:cui",
            "position": "",
            "tag": "s|cuboid",
            "wire": "737c6375626f6964",
        }
        left = dict(observation(), updates=[packet])
        for change in [
            dict(packet, recipient="guest1"),
            dict(packet, wire="737c6375626f6965"),
            dict(packet, tag="s|sphere"),
        ]:
            right = dict(left, updates=[change])
            self.assertEqual(compare([left], [right])["counts"], {"updates": 1})

    def test_same_rgb_still_checks_click_targets(self):
        left = observation()
        right = observation()
        left["messages"][0]["spans"][0]["style"] = {"color": "light_purple"}
        style = {"color": "#FF55FF"}
        right["messages"][0]["spans"][0]["style"] = style
        self.assertEqual(compare([left], [right])["matching"], 1)
        style["click_event"] = {"action": "run_command", "command": "//undo"}
        self.assertEqual(compare([left], [right])["counts"], {"style": 1})

    def test_equivalent_components_and_different_styles(self):
        candidate = observation()
        candidate["messages"][0]["spans"] = [
            {"text": "1", "rgb": "ff55ff"},
            {"text": " block", "rgb": "ff55ff"},
        ]
        self.assertEqual(compare([observation()], [candidate])["matching"], 1)
        candidate["messages"][0]["spans"][0]["rgb"] = "ffffff"
        self.assertEqual(compare([observation()], [candidate])["counts"], {"style": 1})

    def test_matching_chat_cannot_hide_missing_edits(self):
        candidate = observation()
        candidate["volume"].update(hash="air", changed=0)
        report = compare([observation()], [candidate])
        self.assertEqual(report["matching"], 0)
        self.assertEqual(report["counts"], {"changed": 1, "hash": 1})

    def test_player_state_nbt_and_completion_ranges(self):
        for field in ["position", "items", "suggestions", "blockEntities"]:
            with self.subTest(field=field):
                candidate = observation()
                data = candidate["volume"] if field == "blockEntities" else candidate
                data[field] = "modified"
                self.assertEqual(
                    compare([observation()], [candidate])["counts"], {field: 1}
                )

    def test_reject_truncated_or_reordered_traces(self):
        for candidate in [
            [],
            [dict(observation(), step=2)],
            [dict(observation(), actor="guest")],
        ]:
            with self.subTest(candidate=candidate), self.assertRaises(ValueError):
                compare([observation()], candidate)

    def test_async_rejections_are_distinct_from_completions(self):
        expected = dict(observation(), outcome="completed")
        actual = dict(observation(), outcome="rejected")
        self.assertEqual(compare([expected], [actual])["counts"], {"outcome": 1})

    def test_require_pinned_baseline_and_matched_environments(self):
        plan = {"jar": REFERENCE, "script": "abc", "version": "stock"}
        env = {"versions": {"minecraft": "26.4.1", "worldedit": "stock"}, "seed": 1}
        ref = plan, env, []
        candidate = dict(plan, jar="candidate", version="product")
        run = dict(env, versions={"minecraft": "26.4.1", "rustedit": "product"})
        compatible(ref, (candidate, run, []))
        for ids in [
            {},
            {"worldedit": "product"},
            {"rustedit": "other"},
            {"rustedit": "product", "worldedit": "stock"},
        ]:
            with self.subTest(versions=ids), self.assertRaises(ValueError):
                compatible(
                    ref,
                    (candidate, dict(run, versions={"minecraft": "26.4.1", **ids}), []),
                )
        for bad in [
            (dict(candidate, script="other"), run, []),
            (dict(candidate, selection_packets=True), run, []),
            (dict(candidate, shared_server_cache=True), run, []),
            (candidate, dict(run, seed=2), []),
            (
                candidate,
                dict(run, versions=dict(run["versions"], minecraft="other")),
                [],
            ),
        ]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                compatible(ref, bad)
        with self.assertRaises(ValueError):
            compatible((dict(plan, jar="other"), env, []), ref)

    def test_detect_tampering_and_incomplete_footer(self):
        CACHE.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=CACHE) as temp:
            folder = Path(temp)
            command = folder / "commands.txt"
            command.write_text("[basic]\n//set stone\n")
            plan = folder / "plan.json"
            plan.write_text(
                json.dumps(
                    {
                        "schema": 1,
                        "host": "dedicated",
                        "version": "test",
                        "script": digest(command),
                    }
                )
            )
            env = {
                "record": "environment",
                "schema": 1,
                "host": "dedicated",
                "versions": {"rustedit": "test"},
            }
            trace = folder / "trace.jsonl"
            complete = folder / "complete.json"
            for steps in [0, 1]:
                rows = [
                    env,
                    observation(),
                    {"record": "complete", "steps": steps, "timeouts": 0},
                ]
                trace.write_text("\n".join(map(json.dumps, rows)))
                complete.write_text(
                    json.dumps(
                        {"trace": digest(trace), "plan": digest(plan), "files": {}}
                    )
                )
                if steps == 0:
                    with self.assertRaises(ValueError):
                        load(folder)
            self.assertEqual(load(folder)[2], [observation()])
            plan.write_text(
                json.dumps(dict(json.loads(plan.read_text()), selection_packets=True))
            )
            complete.write_text(
                json.dumps({"trace": digest(trace), "plan": digest(plan), "files": {}})
            )
            with self.assertRaisesRegex(
                ValueError, "inconsistent block packet capture"
            ):
                load(folder)
            trace.write_text(trace.read_text() + "\n")
            with self.assertRaisesRegex(ValueError, "modified trace"):
                load(folder)
