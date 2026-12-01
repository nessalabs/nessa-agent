"""Verify conversation-scoped forwarding against an explicitly selected Boat gateway."""
import os
import subprocess
from pathlib import Path

import pytest
from spec_test import specs

ROOT = Path(__file__).resolve().parents[3]


@specs("PREVIEW-001", "PREVIEW-002", "PREVIEW-003", "PREVIEW-004", "PREVIEW-005", "PREVIEW-006", "PREVIEW-007")
def test_forwarded_cloud_service():
    if not os.getenv("NESSA_PREVIEW_GATEWAY"):
        pytest.skip("requires a Boat preview gateway and a macOS desktop")
    subprocess.run(["node_modules/.bin/tsx", "verification/desktop/scripts/cloud-preview/native.mjs"],
                   cwd=ROOT, timeout=150, check=True)
