"""Cooperate with an explicitly configured local Minecraft scheduler."""

import os
import runpy
from contextlib import contextmanager, nullcontext
from pathlib import Path


def validate_host(*, client):
    """Reject a client in a server-only job before resolving launch tools."""
    if type(client) is not bool:
        raise ValueError("Expected a client or server launch")
    if client and "server" in (
        os.environ.get("RF_MC_KIND"),
        os.environ.get("RF_RESERVATION_KIND"),
    ):
        raise ValueError("Cannot launch a client under a server-only reservation")


def launch_env(java, *, client):
    """Capture the active lease at spawn time, after scheduler admission."""
    validate_host(client=client)
    env = dict(os.environ, JAVA_HOME=str(java))
    if env.get("RF_RESERVATION"):
        env["RF_MC_KIND"] = "client" if client else "server"
    return env


@contextmanager
def _owned_launch(reserve, label, kind, benchmark):
    with reserve(label, kind, benchmark=benchmark, lifetime=True) as lease:
        if not lease or not os.environ.get("RF_GAME_LIFETIME"):
            raise ValueError("Scheduler did not issue a game lifetime")
        yield lease


def reservation(label, *, client, benchmark=False):
    """Require each launcher to declare whether it needs a client."""
    validate_host(client=client)
    if "RF_GAME_LIFETIME" in os.environ:
        raise ValueError("Cannot reuse an inherited game lifetime")
    inherited = "RF_RESERVATION" in os.environ or "RF_RESERVATION_KIND" in os.environ
    script = os.environ.get("RF_MC_QUEUE")
    if script is None:
        local = Path(__file__).resolve().parents[2] / ".rf-dev" / "mc_queue.py"
        if not local.parent.exists() and not local.parent.is_symlink():
            if inherited:
                raise ValueError("Missing scheduler under an inherited reservation")
            return nullcontext(())
        script = local
    if not Path(script).is_file():
        raise FileNotFoundError(
            f"Minecraft scheduler missing at {script}. Repair the checkout or set RF_MC_QUEUE."
        )
    hooks = runpy.run_path(str(Path(script).resolve(strict=True)))
    kind = "client" if client else "server"
    if hooks.get("GAME_LIFETIME") is True:
        if "reserve_launch" not in hooks:
            raise ValueError("Missing game lifetime reservation hook")
        return _owned_launch(hooks["reserve_launch"], label, kind, benchmark)
    if "reserve_launch" in hooks:
        if benchmark:
            return hooks["reserve_launch"](label, kind, benchmark=True)
        return hooks["reserve_launch"](label, kind)
    if inherited:
        raise ValueError("Nested game launches require a scheduler with reserve_launch")
    if benchmark:
        return hooks["acquire"](label, "bench")
    if client and "acquire" in hooks:
        return hooks["acquire"](label, kind)
    return hooks["reserve"](label)
