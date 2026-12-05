import { readdirSync } from "node:fs"

const directory = new URL("./enterprise/", import.meta.url)

export async function loadEnterpriseScenarios(from = directory) {
  const files = readdirSync(from)
    .filter((file) => file.endsWith(".mjs") && !file.endsWith(".test.mjs"))
    .sort()
  const modules = await Promise.all(files.map((file) => import(new URL(file, from))))
  return files.map((file, at) => {
    const { PHRASES, turns } = modules[at]
    if (!PHRASES || typeof turns !== "function")
      throw new Error(`scenarios/enterprise/${file} exports no PHRASES and turns`)
    return { file, PHRASES, turns }
  })
}

export function checkPhrases(scenarios, taken) {
  const owner = new Map(Object.values(taken).map((phrase) => [phrase, "stress.mjs"]))
  for (const { file, PHRASES } of scenarios)
    for (const phrase of Object.values(PHRASES)) {
      const clash = [...owner.keys()].find(
        (other) => other.includes(phrase) || phrase.includes(other),
      )
      if (clash !== undefined)
        throw new Error(
          `scenarios/enterprise/${file} phrase ${JSON.stringify(phrase)} overlaps ${owner.get(clash)}'s ${JSON.stringify(clash)}`,
        )
      owner.set(phrase, file)
    }
}

export const ENTERPRISE = await loadEnterpriseScenarios()

export function enterpriseTurns(options, taken = {}, scenarios = ENTERPRISE) {
  checkPhrases(scenarios, taken)
  return scenarios.flatMap(({ turns }) => turns(options))
}
