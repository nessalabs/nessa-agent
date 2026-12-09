# Talk WebRTC Capture Lease Handoff

## Rules

### TALK-001: Talk WebRTC transport holds and releases the capture lease cleanly across aborts and reconnects

- `grant-then-abort`, `abort-while-reading-tracks`, `late-grant-after-reconnect`, `abort-before-answer-finishes`, `abort-before-open-answer-finishes`, `busy-before-permission`, `throwing-track-keeps-lease`, and `live-track-keeps-lease` all preserve single-owner capture lease invariants.
- **Check**: `verification/eval/desktop/stories/talk-permission-handoff.ts` (`TALK-001|talk-webrtc-capture-lease-handoff`).
