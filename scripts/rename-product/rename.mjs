import { declaredRenames } from "./align.mjs"
import { renameContract } from "./contract.mjs"
import { applyEdits, joinEdits } from "./edits.mjs"
import { changesIn, planRename } from "./plan.mjs"
import { schemaReadEdits } from "./schema-reads.mjs"
import { decideText, textMatches } from "./text.mjs"

const languageOf = (file) => (file.endsWith(".rs") ? "rust" : "typescript")

const sum = (counts) => Object.values(counts).reduce((total, count) => total + count, 0)

function namesDeclared(before, after) {
  return [...before]
    .filter(([file]) => /\.(rs|ts)$/.test(file))
    .map(([file, text]) => ({
      file,
      ...declaredRenames(text, after.get(file), languageOf(file)),
    }))
}

export async function renameProduct({ tree, table, earlier, decisions, tools }) {
  const contract = tree.contract()
  const plan = planRename({ table, earlier, contract })
  const changes = changesIn(plan)
  if (sum(changes) === 0) return { changes, files: new Map(), problems: [] }

  const generator = joinEdits(
    tree.generatorSources().flatMap(([file, text]) => schemaReadEdits(file, text, plan)),
  )
  const generatorFiles = new Map(
    [...generator].map(([file, edits]) => [file, applyEdits(tree.read(file), edits)]),
  )
  const generate = (options) =>
    tools.generate(renameContract(contract, plan, options), generatorFiles)
  const generated = await generate({ apart: false })
  const declared = namesDeclared(tree.generated(), await generate({ apart: true }))
  const compiled = []
  const missed = []
  for (const [language, rename] of [
    ["typescript", tools.typescript],
    ["rust", tools.rust],
  ]) {
    const result = await rename(
      declared.filter(({ file, names }) => languageOf(file) === language && names.length),
    )
    compiled.push(...result.edits)
    missed.push(...result.missed)
  }
  const written = (file) => generated.has(file) || generatorFiles.has(file)
  const uses = compiled.filter(({ file }) => !written(file))
  const text = decideText({
    matches: textMatches({
      files: tree.sources().filter(([file]) => !written(file)),
      plan,
      permissions: tree.permissions(),
    }),
    decisions,
    taken: new Set(uses.map(({ file, start }) => `${file}:${start}`)),
  })
  const problems = [
    ...missed.map(({ file, start, from, why }) => `${file} at ${start}: ${from}: ${why}`),
    ...text.stale.map(
      (decision) => `decision matches nothing: ${JSON.stringify(decision)}`,
    ),
  ]
  const edits = joinEdits([...uses, ...text.edits])
  const files = new Map([
    ...generated,
    ...generatorFiles,
    ...[...edits].map(([file, list]) => [file, applyEdits(tree.read(file), list)]),
  ])
  return { changes, files, edits, problems, undecided: text.undecided }
}

export function finish(result, { dryRun, write }) {
  const open = result.problems.length + (result.undecided?.length ?? 0)
  if (dryRun || result.files.size === 0) return { open, wrote: false, failed: false }
  if (open > 0) return { open, wrote: false, failed: true }
  write(result.files)
  return { open, wrote: true, failed: false }
}
