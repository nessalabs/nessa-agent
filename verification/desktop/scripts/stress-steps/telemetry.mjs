import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { otelIds } from "../lib/fake-otlp.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled, turnOrigins } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "telemetries",
  default: 1,
  what: "typed turns checked in the turn-origin audit (person, the window's client, not spoken) and as a turn span exported to a fake OpenTelemetry collector, with none of the message's words",
  after: 120,
}

/**
 * telemetry: a typed message from the window: its turn-origin audit record
 * says a person sent it through `nessa-panel` (the desktop window), not spoken,
 * and the gateway (started with `telemetry.otel` on, naming a
 * fake collector) exports its `nessa.turn` span, admitted
 * and completed, and the SDK's `invoke_agent` span inside it,
 * holding its ids and none of its words. The `voice` step checks its spoken turn's record says
 * spoken
 */
export default async function telemetryStep(run, step, failures) {
  const collector = run.stack.collector
  if (!collector) {
    failures.push("the stack was started without the fake OpenTelemetry collector")
    return
  }
  const text = prompt(run, STRESS.reply, step, " telemetry")
  const seen = await send(run, run.main.id, text, failures)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  // Where it came from is audit: written before the turn was admitted.
  const origin = turnOrigins(run).find(
    (record) =>
      record.target?.conversationId === run.main.id &&
      record.target?.executionId === turn.executionId,
  )
  if (
    origin?.kind !== "conversation_turn_origin" ||
    origin.origin?.kind !== "person" ||
    origin.sentFrom?.client !== "nessa-panel" ||
    origin.sentFrom?.spoken !== false
  )
    failures.push(`the typed turn's origin record is ${JSON.stringify(origin)}`)
  // What happened to it is telemetry: the turn's span, ended when the agent
  // finished it, reaches the collector within the exporter's batch delay.
  // (`nessa.turn.dispatched` is told only for a turn that waited in the
  // queue; this one ran at once.)
  const exported = await waitFor(
    () =>
      collector.holds(
        run.main.id,
        turn.executionId,
        "nessa.turn",
        "nessa.turn.admitted",
        "completed",
      ),
    20_000,
  )
  if (!exported)
    failures.push(
      `the collector got ${collector.exports()} exports, none telling turn ${turn.executionId} admitted and completed`,
    )
  // The SDK's own span of the agent's turn, told inside the turn's span:
  // in its trace, with the turn's span as its parent.
  const turnIds = otelIds(`${run.main.id}/${turn.executionId}`, "turn")
  const agentSpan = await waitFor(
    () =>
      collector
        .spans()
        .some(
          (span) =>
            span.name.startsWith("invoke_agent") &&
            span.traceId === turnIds.traceId &&
            span.parentSpanId === turnIds.spanId,
        ),
    20_000,
  )
  if (!agentSpan)
    failures.push(
      `no exported invoke_agent span sits under turn ${turn.executionId}'s span`,
    )
  if (!collector.holds("nessa.origin.kind", "person", "nessa-panel"))
    failures.push("no exported turn says it came from a person through nessa-panel")
  // Ids, kinds and counts only: never what anyone wrote.
  if (collector.anyHolds(text)) failures.push("an export holds the words of the message")
}
