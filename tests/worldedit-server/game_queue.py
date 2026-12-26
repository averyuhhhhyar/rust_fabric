"""Cooperate with an explicitly configured local Minecraft scheduler."""

import os
import runpy
from contextlib import nullcontext
from pathlib import Path


def reservation(label, *, benchmark=False):
    """Return the configured lease context, or a no-op on standalone CI."""
    script = os.environ.get("RF_MC_QUEUE")
    if script is None:
        local = Path(__file__).resolve().parents[2] / ".rf-dev" / "mc_queue.py"
        if not local.parent.exists() and not local.parent.is_symlink():
            return nullcontext(())
        script = local
    if not Path(script).is_file():
        raise FileNotFoundError(
            f"Minecraft scheduler missing at {script}. Repair the checkout or set RF_MC_QUEUE."
        )
    hooks = runpy.run_path(str(Path(script).resolve(strict=True)))
    if benchmark:
        return hooks["acquire"](label, "bench")
    return hooks["reserve"](label)
