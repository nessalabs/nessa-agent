import { expect, it } from "vitest"
import { ProductMethod } from "../generated/product.js"
import { countedIds } from "../ports/testing/counted-ids.js"
import { FakeWire } from "../ports/testing/fake-wire.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { WireSession } from "./wire-session.js"

function connected() {
  const clock = new ManualClock()
  const wire = new FakeWire()
  wire.accept()
  const session = new WireSession(wire, { clock, newRunId: countedIds().runId })
  session.endWhenSilent()
  const asked = () =>
    wire.sent
      .map((text) => JSON.parse(text) as { id: string; method: string })
      .filter(({ method }) => method === ProductMethod.ConnectionGet)
  return { clock, wire, session, asked }
}
const event = JSON.stringify({
  type: "event",
  event: "follows.changed",
  payload: {},
  seq: 1,
  stateVersion: 0,
})

it("[CALL-012|test|gone-gateway] ends a silent connection so that it may be opened again", async () => {
  const { clock, session, asked } = connected()
  const waiting = session
    .request(ProductMethod.SessionsSend, {}, { atLeastMs: 368_000 })
    .catch((error: unknown) => error)
  await clock.advance(20_000)
  expect(asked()).toHaveLength(1)
  await clock.advance(14_999)
  expect(session.isOpen).toBe(true)
  await clock.advance(1)
  expect(session.isOpen).toBe(false)
  expect(session.termination).toMatchObject({
    closeReason: "transport_interrupted",
    retryable: true,
  })
  expect(await waiting).toEqual(session.termination)
  expect(clock.waiting).toBe(0)
})

it("[CALL-012|test|anything-counts] takes any message as a sign of life, also a refusal", async () => {
  const { clock, wire, session, asked } = connected()
  await clock.advance(19_000)
  wire.say(event)
  await clock.advance(10_000)
  expect(asked()).toHaveLength(0)
  await clock.advance(10_000)
  const [{ id }] = asked()
  const error = { code: "busy", message: "busy" }
  wire.say(JSON.stringify({ type: "res", id, ok: false, error }))
  await clock.advance(19_000)
  expect(session.isOpen).toBe(true)
  session.close()
  expect(clock.waiting).toBe(0)
})

it("[CALL-012|test|long-upload] gives what it sent the time to arrive", async () => {
  const { clock, session } = connected()
  for (let part = 0; part < 10; part++)
    session.send("attachments.writeUpload", { bytes: "x".repeat(40_000) }, () => {})
  await clock.advance(70_000)
  expect(session.isOpen).toBe(true)
  await clock.advance(30_000)
  expect(session.isOpen).toBe(false)
})
