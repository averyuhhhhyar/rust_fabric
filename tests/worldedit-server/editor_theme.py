"""Project command-owned RustEdit presentation while retaining raw stock evidence."""

import hashlib
import json
import re
from copy import deepcopy

from editor_version import _expected as version_messages
from editor_version import assert_version
from matrix import DEPRECATED, handlers

# The registered command catalog is the allowlist. In particular, never
# recolor /setblock, chat, or Brigadier's unrecognized-command feedback.
COLORS = {
    "light_purple": "ff5555",
    "red": "aa0000",
    "gold": "ff8080",
    "yellow": "ffb3b3",
    "aqua": "ffb3b3",
}
MESSAGE = {
    "This functionality is disabled (see WorldEdit configuration).": "This functionality is disabled (see RustEdit configuration).",
    "WorldEdit report written to ": "RustEdit report written to ",
}
EDIT = {"/we", "/worldedit"}


def catalog_roots(data):
    """Include only upstream-supported literals, never arbitrary command text."""
    entries = json.loads(data)
    if not isinstance(entries, list) or not entries:
        raise ValueError("Expected a WorldEdit command catalog")
    paths = {path for command in handlers(entries) for path in command.paths}
    if (
        not DEPRECATED <= paths
        or not {"//set", "//replace", "//sphere", "/tool tree", "/tool unbind"} <= paths
    ):
        raise ValueError("Incomplete WorldEdit command catalog")
    return {path.split()[0] for path in paths} - DEPRECATED


def _message(message, root):
    spans = message["spans"]
    if not spans:
        return
    if "".join(span["text"] for span in spans) != message["text"]:
        raise ValueError("Message contents differ from the recorded components")
    heading = (
        len(spans) >= 5
        and spans[0]["style"].get("strikethrough") is True
        and re.fullmatch("-+", spans[0]["text"])
        and spans[1]["text"] == spans[3]["text"] == " "
        and spans[4] == spans[0]
    )
    if heading:
        title = spans[2]
        title["style"].update(color="#ff5555", bold=True)
        if root in EDIT | {"//help", "/help"} and title["text"] == "Help":
            title["text"] = "RustEdit Help"
            spans[0]["text"] = spans[4]["text"] = "-" * 16
    for span in spans:
        style = span["style"]
        color = style.get("color")
        text = span["text"]
        if (
            text == "WARNING: "
            and root in ("/brush", "/br")
            and color == "red"
            and style.get("bold") is True
        ) or (
            color == "gold"
            and text.startswith("Note: Interpolation is not yet supported")
        ):
            style["color"] = "gold"
            continue
        if color in COLORS:
            style["color"] = "#" + COLORS[color]
        elif color == "dark_green" and root in {
            "/schem",
            "/schematic",
            "//schem",
            "//schematic",
        }:
            style["color"] = "#ff8080"
        if root in EDIT | {"//help", "/help"}:
            click = style.get("click_event", {})
            command = click.get("command", "")
            if click.get("action") == "run_command" and command.startswith(
                "/worldedit help "
            ):
                click["command"] = (
                    "/rustedit help " + command[len("/worldedit help ") :]
                )
        if text in MESSAGE:
            span["text"] = MESSAGE[text]
    message["text"] = "".join(span["text"] for span in spans)


def _row(row, actual, roots, version):
    """Only transform command-owned presentation. Never alter outcomes, world or actors."""
    fields = row["input"].split()
    if (
        row["record"] != "command"
        or row["outcome"] == "rejected"
        or not fields
        or fields[0].lower() not in roots
    ):
        return row
    root = fields[0].lower()
    expected = deepcopy(row)
    for channel in ("messages", "serverMessages"):
        messages = expected.get(channel, [])
        if (
            root in EDIT
            and len(fields) == 2
            and fields[1].lower() in ("ver", "version")
            and len(messages) == 4
            and messages[0]["text"].startswith("WorldEdit version ")
        ):
            # Product version, URL, platform, capability names, styles and
            # metadata are all independently asserted before this substitution.
            wanted = version_messages(version)
            if (
                messages[1]["text"] != "https://github.com/EngineHub/WorldEdit/"
                or not messages[2]["text"].startswith(
                    "------------------ Platforms ------------------\n* Fabric-Official("
                )
                or messages[3]["text"]
                != wanted[3]["text"].replace("Fabric-Rust", "Fabric-Official")
                or any(message["overlay"] is not False for message in messages)
            ):
                raise ValueError("Unknown reference version response")
            if actual.get(channel) == wanted:
                assert_version(actual[channel], version)
            expected[channel] = wanted
        else:
            for message in messages:
                _message(message, root)
    return expected


def themed(stock, candidate, catalog, version, compare):
    roots = catalog_roots(catalog)
    expected = []
    changes = []
    for left, right in zip(stock, candidate, strict=True):
        row = _row(left, right, roots, version)
        if row != left:
            changes.append(left["step"])
        expected.append(row)
    return {
        **compare(expected, candidate),
        "catalog": hashlib.sha256(catalog).hexdigest(),
        "deprecated": sorted(DEPRECATED),
        "presentation_steps": changes,
    }
