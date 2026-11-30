"""Check the desktop host privileges that would apply to a new browser pane."""

import json
from pathlib import Path

from spec_test import spec


@spec("PREVIEW-008", "Remote web content receives no desktop capability grant")
def test_desktop_capability_manifests_are_local():
    root = Path(__file__).resolve().parents[3]
    manifests = sorted((root / "src-tauri" / "capabilities").glob("*.json"))
    assert manifests, "the desktop capability manifests must be present"
    for manifest in manifests:
        capability = json.loads(manifest.read_text(encoding="utf-8"))
        assert "remote" not in capability, manifest.name
