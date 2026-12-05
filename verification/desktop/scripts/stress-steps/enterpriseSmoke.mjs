import {
  PHRASES,
  SAID,
} from "../../../../scripts/mcp-test-server/scenarios/enterprise/P2-5.mjs"
import { prompt, seenTurns, send, settled } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "enterpriseSmokes",
  default: 0,
  what: "a scripted turn whose model call goes through the egress process to the fake provider, which sees a known key and never the agent's own credential",
  after: 900,
  needs: ["modelProvider", "egressProxy", "enterpriseOrg"],
}

export function smokeAnswer(parts) {
  const text = JSON.stringify(parts ?? [])
  const at = text.indexOf(SAID.enterpriseSmoke)
  if (at < 0) return null
  const tail = text.slice(at)
  return {
    status: Number(/status=(\d+)/.exec(tail)?.[1] ?? NaN),
    providerRequestId: /provider=(req_fake_\d+)/.exec(tail)?.[1] ?? null,
    credential: /credential=([0-9a-f]{16}|none)/.exec(tail)?.[1] ?? null,
  }
}

export function smokeFailures(answer, seen) {
  if (!answer) return ["the smoke turn said no model answer"]
  const failures = []
  if (answer.status !== 200)
    failures.push(`the smoke model call answered ${answer.status}`)
  const upstream = seen.find(
    (record) => record.providerRequestId === answer.providerRequestId,
  )
  if (!upstream) failures.push(`the fake provider never saw ${answer.providerRequestId}`)
  else {
    if (upstream.credential !== "known")
      failures.push(
        `${answer.providerRequestId} reached the provider with an ${upstream.credential} credential`,
      )
    if (
      upstream.fingerprint &&
      answer.credential &&
      upstream.fingerprint.slice(0, 12) === answer.credential.slice(0, 12)
    )
      failures.push("the agent's own credential reached the provider")
  }
  return failures
}

export default async function enterpriseSmokeStep(run, step, failures) {
  const provider = run.stack.fixtures.modelProvider
  const text = prompt(run, PHRASES.enterpriseSmoke, step)
  const seen = await seenTurns(run, run.main.id)
  await send(run, run.main.id, text, failures, seen)
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  if (!turn) return
  failures.push(
    ...smokeFailures(smokeAnswer(turn.parts), provider.seen()).map(
      (each) => `enterpriseSmoke: ${each}`,
    ),
  )
}
