# Turn origin audit and OpenTelemetry export

## User intent

Every turn sent through the gateway writes a durable turn-origin audit record
(`origin.kind`, client, and whether it was spoken) before the turn is admitted.
When `telemetry.otel` is enabled in `config.json`, the gateway exports a
`nessa.turn` span (admitted and completed) and child `invoke_agent` span under
the turn's trace and span IDs, carrying only IDs, kinds, and counts and never
the message text.

Source: [ADR 1491 — Telemetry is one dispatcher of generic events; turn origins are audit](../../../docs/adr/todo/1491-one-telemetry-dispatcher.md).

## Requirements

- **TELEM-001**: A typed message sent from the desktop window writes a durable `conversation_turn_origin` audit record (`origin.kind = "person"`, `sentFrom.client = "nessa-panel"`, `sentFrom.spoken = false`) and, with `telemetry.otel.enabled = true`, exports `nessa.turn` (admitted and completed) and a child `invoke_agent` span under the turn's trace and span IDs without exporting any words of the message.
  Required scenarios: typed-turn-origin-audit-and-otel-spans

## Plan

- [x] `eval` `verification/eval/enterprise/stories/telemetry-turn-origin-and-otel.ts` replaces `telemetry.mjs`.

## Verification

- `verification/eval/enterprise/stories/telemetry-turn-origin-and-otel.ts`
