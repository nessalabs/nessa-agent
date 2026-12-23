import { declaredRenames } from "./align.mjs"
import { renameContract } from "./contract.mjs"
import { applyEdits, joinEdits } from "./edits.mjs"
import { changesIn, planRename } from "./plan.mjs"
import { schemaReadEdits } from "./schema-reads.mjs"
import {
  decideText,
  decisionProblems,
  textMatches,
  wordsOfPlan,
  wordsOfTable,
} from "./text.mjs"

const languageOf = (file) => (file.endsWith(".rs") ? "rust" : "typescript")

const sum = (counts) => Object.values(counts).reduce((total, count) => total + count, 0)

function namesDeclared(before, after, plan) {
  return [...before]
    .filter(([file]) => /\.(rs|ts)$/.test(file))
    .map(([file, text]) => {
      const { names } = declaredRenames(text, after.get(file), languageOf(file))
      for (const { from, to, declares } of names) {
        const target = plan.types.get(from)?.target
        if (declares && target !== undefined && target !== to)
          throw new Error(`${file}: ${from} stands where ${to} is, not ${target}`)
      }
      return { file, names }
    })
}

export async function renameProduct({ tree, table, earlier = [], decisions, tools }) {
  const wrong = decisionProblems(decisions)
  if (wrong.length) throw new Error(wrong.join("\n"))
  const contract = tree.contract()
  const plan = planRename({ table, earlier, contract })
  const changes = changesIn(plan)
  if (sum(changes) === 0) {
    const words = wordsOfTable(table, earlier, contract)
    const generatedCode = [...tree.generated().keys()].filter((file) =>
      file.endsWith(".ts"),
    )
    const { read = new Set(), properties } = await tools.typescript(
      generatedCode.map((file) => ({ file, names: [] })),
      words,
    )
    const { edits, undecided } = decideText({
      matches: textMatches({
        files: tree.sources(),
        words,
        properties,
        compiled: (file) => file.endsWith(".rs") || read.has(file),
      }),
      decisions,
      taken: new Set(),
    })
    return {
      changes,
      files: new Map(),
      problems: [],
      undecided: [
        ...undecided,
        ...edits.map((edit) => ({ ...edit, kind: "method", targets: [edit.to] })),
      ],
    }
  }

  const words = wordsOfPlan(plan, tree.elsewhere())
  const placeOf = ({ file, start }) => `${file}:${start}`
  const generatorSources = tree.generatorSources()
  const reads = generatorSources.flatMap(([file, text]) =>
    schemaReadEdits(file, text, plan),
  )
  const generatorText = decideText({
    matches: textMatches({ files: generatorSources, words, compiled: () => false }),
    decisions,
    taken: new Set(reads.map(placeOf)),
  })
  const generator = joinEdits([...reads, ...generatorText.edits])
  const generatorFiles = new Map(
    [...generator].map(([file, edits]) => [file, applyEdits(tree.read(file), edits)]),
  )
  const generate = (options) =>
    tools.generate(renameContract(contract, plan, options), generatorFiles)
  const generated = await generate({ apart: false })
  const left = planRename({ table, earlier, contract: tree.contractIn(generated) })
  if (sum(changesIn(left)) > 0)
    throw new Error("the generator did not work from the renamed contract")
  const declared = namesDeclared(tree.generated(), await generate({ apart: true }), plan)
  const compiled = []
  const missed = []
  const read = new Set()
  const properties = []
  for (const [language, rename] of [
    ["typescript", tools.typescript],
    ["rust", tools.rust],
  ]) {
    const result = await rename(
      declared.filter(({ file }) => languageOf(file) === language),
      words,
    )
    compiled.push(...result.edits)
    missed.push(...result.missed)
    properties.push(...(result.properties ?? []))
    for (const file of result.read ?? []) read.add(file)
  }
  const ours = new Set(generatorSources.map(([file]) => file))
  const uses = [...compiled, ...[...generator.values()].flat()].filter(
    ({ file }) => !generated.has(file),
  )
  const text = decideText({
    matches: textMatches({
      files: tree.sources().filter(([file]) => !generated.has(file) && !ours.has(file)),
      words,
      properties,
      compiled: (file) => file.endsWith(".rs") || read.has(file),
    }),
    decisions,
    taken: new Set(uses.map(placeOf)),
  })
  const problems = [
    ...missed.map(({ file, start, from, why }) => `${file} at ${start}: ${from}: ${why}`),
    ...text.stale
      .filter((decision) => generatorText.stale.includes(decision))
      .map((decision) => `decision matches nothing: ${JSON.stringify(decision)}`),
  ]
  const edits = joinEdits([...uses, ...text.edits])
  const files = new Map([
    ...generated,
    ...[...edits].map(([file, list]) => [file, applyEdits(tree.read(file), list)]),
  ])
  const undecided = [...generatorText.undecided, ...text.undecided]
  return { changes, files, edits, problems, undecided }
}

export function finish(result, { dryRun, write }) {
  const open = result.problems.length + (result.undecided?.length ?? 0)
  if (dryRun) return { open, wrote: false, failed: false }
  if (open > 0) return { open, wrote: false, failed: true }
  if (result.files.size === 0) return { open, wrote: false, failed: false }
  write(result.files)
  return { open, wrote: true, failed: false }
}
