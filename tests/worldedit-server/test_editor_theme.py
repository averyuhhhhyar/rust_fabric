"""Mutation checks for the opt-in RustEdit presentation comparison."""

import json
import unittest
from copy import deepcopy

from compare import compare
from editor_theme import catalog_roots, themed
from editor_version import _expected
from matrix import DEPRECATED
from test_compare import observation
from test_matrix import command, subcommands


def _catalog():
    entries = [command(name[1:]) for name in DEPRECATED]
    entries += [
        command("brush", "br"),
        command("/set"),
        command("/replace"),
        command("/sphere"),
        command("/perf"),
        command(
            "worldedit", "we", parts=[subcommands(command("help"), required=False)]
        ),
        command("tool", parts=[subcommands(command("tree"), command("unbind"))]),
    ]
    return json.dumps(entries).encode()


def _row(text, color):
    row = observation()
    row["messages"] = [
        {
            "text": text,
            "overlay": False,
            "spans": [{"text": text, "style": {"color": color}}],
        }
    ]
    return row


def adjusted(stock, candidate):
    return themed([stock], [candidate], _catalog(), "test", compare)


class EditorTheme(unittest.TestCase):
    def test_catalog_excludes_deprecated_roots(self):
        roots = catalog_roots(_catalog())
        self.assertFalse(DEPRECATED.intersection(roots))
        self.assertIn("/tool", roots)
        with self.assertRaises(ValueError):
            catalog_roots(b"[]")

    def test_approved_colors_and_strict_evidence(self):
        for before, after in [
            ("light_purple", "#ff5555"),
            ("red", "#aa0000"),
            ("gold", "#ff8080"),
            ("yellow", "#ffb3b3"),
            ("aqua", "#ffb3b3"),
        ]:
            with self.subTest(color=before):
                left = _row("text", before)
                right = _row("text", after)
                saved = deepcopy(left)
                self.assertEqual(adjusted(left, right)["matching"], 1)
                self.assertEqual(left, saved)
                self.assertEqual(compare([left], [right])["counts"], {"style": 1})
                self.assertEqual(adjusted(left, left)["matching"], 0)
        warning = _row("WARNING: ", "red")
        warning["input"] = "/brush apply sphere 2 item stone"
        warning["messages"][0]["spans"][0]["style"]["bold"] = True
        target = deepcopy(warning)
        target["messages"][0]["spans"][0]["style"]["color"] = "gold"
        self.assertEqual(adjusted(warning, target)["matching"], 1)
        self.assertEqual(adjusted(warning, warning)["matching"], 0)

    def test_message_and_gameplay_mutations_fail(self):
        left = _row("Observed", "light_purple")
        right = _row("Observed", "#ff5555")
        for change in [
            "hash",
            "message",
            "overlay",
            "hover",
            "click",
            "suggestion",
            "outcome",
            "position",
            "items",
            "server",
        ]:
            with self.subTest(change=change):
                actual = deepcopy(right)
                message = actual["messages"][0]
                if change == "hash":
                    actual["volume"]["hash"] = "another state"
                elif change == "message":
                    message["text"] = "lost"
                elif change == "overlay":
                    message["overlay"] = True
                elif change in ("hover", "click"):
                    message["spans"][0]["style"][change + "_event"] = {
                        "action": "changed"
                    }
                elif change == "suggestion":
                    actual["suggestions"] = [{"text": "ignored"}]
                elif change == "outcome":
                    actual["outcome"] = "rejected"
                elif change == "position":
                    actual["position"] = [0, 0, 0]
                elif change == "items":
                    actual["items"] = {"0": "stone"}
                else:
                    actual["serverMessages"] = []
                    left = dict(left, serverMessages=left["messages"])
                self.assertEqual(adjusted(left, actual)["matching"], 0)

    def test_external_feedback_and_rejections_stay_exact(self):
        for attributes in [
            {"input": "/setblock 1 2 3 stone"},
            {"input": "//fast"},
            {"outcome": "rejected"},
            {"record": "suggest"},
        ]:
            left = dict(_row("unchanged", "red"), **attributes)
            self.assertEqual(adjusted(left, left)["matching"], 1)
            self.assertEqual(
                adjusted(left, dict(_row("unchanged", "#aa0000"), **attributes))[
                    "matching"
                ],
                0,
            )

    def test_branded_version_and_registered_capabilities(self):
        stock = observation()
        stock["input"] = "/we version"
        target = dict(stock, messages=_expected("test"))
        stock["messages"] = [
            _row(text, "light_purple")["messages"][0]
            for text in (
                "WorldEdit version 7.4.7-beta-01",
                "https://github.com/EngineHub/WorldEdit/",
                "------------------ Platforms ------------------\n* Fabric-Official(7.4.7-beta-01+1139169)\n",
                target["messages"][3]["text"].replace("Fabric-Rust", "Fabric-Official"),
            )
        ]
        self.assertEqual(adjusted(stock, target)["matching"], 1)
        self.assertEqual(adjusted(stock, stock)["matching"], 0)
        for field, value in (("text", "stale"), ("overlay", True), ("spans", [])):
            altered = deepcopy(target)
            altered["messages"][3][field] = value
            self.assertEqual(adjusted(stock, altered)["matching"], 0)

    def test_help_action_target_and_border(self):
        def make(title, n, color, command):
            pieces = [
                ("-" * n, {"color": color, "strikethrough": True}),
                (" ", {}),
                (title, {} if title == "Help" else {"color": "#ff5555", "bold": True}),
                (" ", {}),
                ("-" * n, {"color": color, "strikethrough": True}),
                (
                    "\n? ",
                    {
                        "color": "gray",
                        "click_event": {"action": "run_command", "command": command},
                    },
                ),
            ]
            row = _row("".join(x for x, _ in pieces), "")
            row["input"] = "/we help"
            row["messages"][0]["spans"] = [{"text": x, "style": s} for x, s in pieces]
            return row

        left = make("Help", 20, "yellow", "/worldedit help //set")
        right = make("RustEdit Help", 16, "#ffb3b3", "/rustedit help //set")
        self.assertEqual(adjusted(left, right)["matching"], 1)
        right["messages"][0]["spans"][-1]["style"]["click_event"]["command"] = (
            "/rustedit help //cut"
        )
        self.assertEqual(adjusted(left, right)["matching"], 0)
