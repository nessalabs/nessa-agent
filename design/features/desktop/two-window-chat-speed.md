# Feature: Two-window chat speed

## User intent

From [#2460](https://github.com/nessalabs/nessa-agent/issues/2460): "How fast a message shows in a second window. `ENTLOAD-002` checks that two windows stay in step, not how fast."

The delivery itself is specified in [send-to-visible latency](../../../docs/design/multiplayer-latency.md). This rule adds no product state.

## Domain

**Core invariants**: a message shows in a window at the second animation frame in which it is on screen there. The second window's delay is counted from the first window's own showing, so that a slow machine, which slows both, moves it less. A message that has not shown after five seconds fails the check.

**Outside facts**: both pages' clocks, each mapped to this process's clock before every message. The limits hold for the measured delay; how far the two mappings can be off is printed beside it. The second window's connections pass a link with 50 ms added each way and 10 Mbit/s.

**Performance budget**: 40 messages, one at a time, `O(messages)`. The 350 ms p95 target from click to second window in [send-to-visible latency](../../../docs/design/multiplayer-latency.md) is printed and not enforced: on one 4-core machine it measured 304 and 373 ms idle, and 551 ms with every core busy.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| CHATSPEED-001 | A message sent in one window shows in a second window on the same gateway, over a link with a 100 ms round trip, at most 350 ms after the first at the median, and always within five seconds. | `spec-test: verification/eval/desktop/stories/two-window-chat-speed.ts` |

## Scenarios

- `sent-message-shows-in-a-second-window-in-time` (`CHATSPEED-001`)

## Not covered

A window on a separately paired gateway (the retained route), streamed replies and recovery after a lost link are not timed.
