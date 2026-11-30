"""The host binary and a desktop session are needed to launch both browsers."""

import os
import subprocess
from pathlib import Path

import pytest
from spec_test import spec


@spec("PREVIEW-009", "The native pane hands its current local URL to the system browser")
def test_native_pane_and_system_browser():
    if os.environ.get("NESSA_VERIFY_NATIVE_BROWSER") != "1":
        pytest.skip("requires a macOS desktop and opens the default browser")
    root = Path(__file__).resolve().parents[3]
    subprocess.run(
        ["cargo", "build", "--locked", "-p", "nessa-app", "--bin", "nessa-app", "--no-default-features"],
        cwd=root, check=True,
    )
    subprocess.run(["node", "verification/desktop/scripts/native-browser-pane.mjs"], cwd=root, check=True)
