"""Exact server feedback for a packaged RustEdit version command."""

from json import dumps

_PRIMARY = "#FF5555"
_ACCENT = "#FF8080"
_GRAY = "#AAAAAA"
_CAPABILITIES = (
    "GAME_HOOKS",
    "CONFIGURATION",
    "USER_COMMANDS",
    "PERMISSIONS",
    "WORLDEDIT_CUI",
    "WORLD_EDITING",
)


def _span(text, color=None, **style):
    if color:
        style["color"] = color
    return {"text": text, "style": style}


def _header(title, width):
    side = _span("-" * width, _GRAY, strikethrough=True)
    return [
        side,
        _span(" "),
        _span(title, _PRIMARY, bold=True),
        _span(" "),
        side,
        _span("\n"),
    ]


def _message(spans):
    return {"text": "".join(s["text"] for s in spans), "overlay": False, "spans": spans}


def _expected(version):
    platform = _header("Platforms", 18)
    platform.extend(
        [
            _span("* ", _GRAY),
            _span(
                "Fabric-Rust",
                _ACCENT,
                hover_event={"action": "show_text", "value": "rustedit"},
            ),
            _span(f"({version}, upstream target 7.4.7-beta-01+113916974)", _GRAY),
            _span("\n"),
        ]
    )
    capabilities = _header("Capabilities", 16)
    for capability in _CAPABILITIES:
        capabilities.extend(
            [
                _span(capability, _ACCENT),
                _span(": ", _GRAY),
                _span("Fabric-Rust", _GRAY),
                _span("\n"),
            ]
        )
    return [
        _message(
            [
                _span("RustEdit", _PRIMARY, bold=True),
                _span(" version ", _PRIMARY),
                _span(version, _ACCENT),
            ]
        ),
        _message(
            [
                _span("Upstream ", _GRAY),
                _span("https://github.com/EngineHub/WorldEdit/", "#FFB3B3"),
            ]
        ),
        _message(platform),
        _message(capabilities),
    ]


def assert_version(messages: list[dict], version: str) -> None:
    """Check the observed JSON, including colors, hover, order and registered CUI."""
    if not isinstance(version, str) or not version.strip():
        raise ValueError("Expected a nonempty release version")
    expected = _expected(version)
    if not isinstance(messages, list) or len(messages) != len(expected):
        raise ValueError("Expected four RustEdit version messages")
    for index, (actual, wanted) in enumerate(zip(messages, expected, strict=True), 1):
        # Distinguish JSON false/true from the numbers 0/1.
        if dumps(actual, sort_keys=True) != dumps(wanted, sort_keys=True):
            raise ValueError(f"RustEdit version message {index} differs")
