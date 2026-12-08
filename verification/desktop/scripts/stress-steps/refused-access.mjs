import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls } from "../lib/selectors.mjs"
import { elevatedAccessAfter, requireStressCapabilities } from "../lib/stress-profile.mjs"
import { readFileSync } from "node:fs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { writeView } from "../lib/scripted-evidence.mjs"
import {
  composerSaysNothing,
  dock,
  pickAccess,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"
import { stopShown } from "../lib/stress-shared/turns.mjs"

export default async function refusedAccessStep(run, step, failures) {
  let text, seen
  if (step.during) {
    text = prompt(run, STRESS.pause, step)
    seen = await send(run, run.main.id, text, failures)
    if (!(await stopShown(run.page)))
      failures.push("Send did not turn into Stop before the refused access choice")
  }
  const before = await readWithReviews(run.client, run.main.id)
  requireStressCapabilities(run.stack.profile, {
    modelId: before.runtime?.model,
    approvalModes: before.approvalModes,
  })
  const recording = readFileSync(run.stack.acpRecording, "utf8")
  const observation = run.accessRefusals.begin({
    conversationId: run.main.id,
    mode: "full",
  })
  let refused = false
  try {
    await pickAccess(run.page, "full")
    if (step.during) await settled(run, run.main.id, seen, text, "completed", failures)
    refused = await waitFor(() => observation.refused(), 20_000)
  } finally {
    const evidence = observation.finish()
    run.accessRefusalEvidence.push(evidence)
    if (run.evidence)
      writeView(
        run.evidence,
        `views/${run.engine}-access-refusals.json`,
        run.accessRefusalEvidence,
      )
    if (
      !refused ||
      evidence.outcome !== "refused" ||
      evidence.code !== "approval_mode_unavailable"
    )
      failures.push(
        `Full was not explicitly refused as unavailable: ${evidence.outcome}/${evidence.code}`,
      )
  }
  const notice = await waitFor(
    async () =>
      (
        (await dock(run.page)
          .locator(composerControls.access)
          .getAttribute("data-tooltip")
          .catch(() => "")) ?? ""
      ).includes("This model doesn’t offer that access."),
    10_000,
  )
  if (!notice) failures.push("the shield did not explain the unavailable access choice")
  await composerSaysNothing(run.page, "of the unavailable access choice", failures)
  const after = await readWithReviews(run.client, run.main.id)
  if (
    before.approvalMode !== "ask" ||
    after.approvalMode !== "ask" ||
    after.runtime?.model !== before.runtime?.model ||
    JSON.stringify(after.approvalModeChange) !==
      JSON.stringify(before.approvalModeChange) ||
    JSON.stringify(after.messages.map((turn) => turn.executionId)) !==
      JSON.stringify(before.messages.map((turn) => turn.executionId))
  )
    failures.push(
      "the refused Full choice changed the selection, pending change or admitted turns",
    )
  if (
    (await dock(run.page)
      .locator(composerControls.access)
      .getAttribute("data-access-mode")) !== composerControls.accessValue.ask
  )
    failures.push("the shield did not retain Ask after the refusal")
  if (elevatedAccessAfter(recording, readFileSync(run.stack.acpRecording, "utf8")))
    failures.push("the refused Full choice reached the provider as elevated access")
}
