import { join } from "node:path"
import { pairedCatalogue } from "../lib/stress-paired-catalogue.mjs"
import { writeFileSync } from "node:fs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "pairedCatalogues",
  default: 1,
  what: "real native paired catalogue cycles through the protected product child",
  after: 220,
  make: (knobs) =>
    knobs.pairedCatalogues > 0
      ? [{ kind: "pairedCatalogue", cycles: knobs.pairedCatalogues }]
      : [],
}

export default async function pairedCatalogueStep(run, step) {
  const result = await pairedCatalogue(step.cycles)
  if (run.evidence)
    writeFileSync(
      join(run.evidence, `paired-catalogue-${run.engine}-${step.index}.json`),
      JSON.stringify(result, null, 2),
    )
}
