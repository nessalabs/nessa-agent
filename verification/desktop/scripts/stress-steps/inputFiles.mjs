import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { uploadedInputFiles } from "../lib/stress-input-files.mjs"
import { expectShown, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "inputFiles",
  default: 1,
  what: "PDF, ZIP and text inputs uploaded by another surface, retained and drawn in the conversation",
  shuffled: 130,
}

export default async function inputFilesStep(run, step, failures) {
  await uploadedInputFiles(run, step, {
    prefix: STRESS.reply,
    settled: (text) => settled(run, run.main.id, new Set(), text, "completed", failures),
    shown: (name) => expectShown(run.page, name, failures, 10000),
  })
}
