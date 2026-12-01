"""The host binary and a desktop session are needed to launch both browsers."""

import os
import subprocess
from pathlib import Path

import pytest
from spec_test import specs


@specs("PREVIEW-009", "PREVIEW-010", "PREVIEW-011", "PREVIEW-014")
def test_native_pane_and_system_browser():
    if os.environ.get("NESSA_VERIFY_NATIVE_BROWSER") != "1":
        pytest.skip("requires a macOS desktop and opens the default browser")
    root = Path(__file__).resolve().parents[3]
    subprocess.run(
        ["cargo", "build", "--locked", "-p", "nessa-app", "--bin", "nessa-app", "--no-default-features"],
        cwd=root, check=True,
    )
    subprocess.run(["node", "verification/desktop/scripts/native-browser-pane.mjs"], cwd=root, check=True)


@specs("PREVIEW-012", "PREVIEW-013")
def test_browser_view_lifetime():
    root = Path(__file__).resolve().parents[3]
    subprocess.run(
        ["pnpm", "exec", "vitest", "run", "src/desktop/browser"],
        cwd=root, check=True,
    )
