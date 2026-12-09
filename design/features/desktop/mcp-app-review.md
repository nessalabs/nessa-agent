# MCP App review cards and message attribution

## User intent

When an MCP App requests a tool call or user message review over a
conversation subscription, the desktop renders an app-origin approval card
naming the app and tool/message, sends the chosen decision for that exact
review ID, keeps the card head inside its bounds at narrow and wide widths,
and labels allowed app-authored messages with `<bdi>`-isolated server and tool
names.

Sources:

- [MCP sessions state](../../../docs/state/services/mcp/sessions.md)
- [Desktop workspace state](../../../docs/state/services/desktop/README.md)

## Requirements

- **APPREV-001**: MCP App tool and message review cards render with app origin, fit narrow and wide widths without overflow, answer the exact review ID, and label allowed app messages with isolated server and tool names.
  Required scenarios: mcp-app-tool-and-message-review-cards

## Plan

- [x] `spec-test` Eval story verifying app-origin tool and message approval cards, width fit, Allow/Deny answers, and landed app message attribution in the real desktop workspace.

## Verification

- `verification/eval/desktop/stories/mcp-app-review.ts`
