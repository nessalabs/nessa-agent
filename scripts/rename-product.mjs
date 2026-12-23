#!/usr/bin/env node
import { readFileSync, writeFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import { lineIndex, rustEdits } from "./rename-product/rust.mjs"
import { finish, renameProduct } from "./rename-product/rename.mjs"
import {
  changedFiles,
  generatorIn,
  openTree,
  readTable,
  stateOf,
  writeResult,
} from "./rename-product/tree.mjs"
import { typescriptEdits, typescriptProjects } from "./rename-product/typescript.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const { values: options } = parseArgs({
  options: {
    "dry-run": { type: "boolean", default: false },
    from: { type: "string", multiple: true, default: [] },
    report: { type: "string" },
  },
})

if (changedFiles(root)) {
  console.error(
    "Commit or put aside your changes first: the script reads the last commit.",
  )
  process.exit(1)
}

const state = stateOf(root)
const tree = openTree(root)
const say = (line) => console.error(line)
const result = await renameProduct({
  tree,
  table: readTable(root),
  earlier: options.from.map((from) => readTable(root, from)),
  decisions: JSON.parse(
    readFileSync(resolve(root, "scripts/rename-product/decisions.json"), "utf8"),
  ),
  tools: {
    generate: generatorIn(root),
    typescript: (declared, words) =>
      typescriptEdits({ root, projects: typescriptProjects, declared, words }),
    rust: (declared) => rustEdits({ root, declared, report: say }),
  },
})

const lineOf = (file, start) => lineIndex(tree.read(file)).position(start).line + 1
if (options.report)
  writeFileSync(
    options.report,
    `${JSON.stringify(
      {
        changes: result.changes,
        problems: result.problems,
        edits: [...(result.edits ?? [])].flatMap(([file, edits]) =>
          edits.map(({ start, from, to }) => ({
            place: `${file}:${lineOf(file, start)}`,
            from,
            to,
          })),
        ),
        undecided: (result.undecided ?? []).map(
          ({ file, start, kind, from, targets }) => ({
            place: `${file}:${lineOf(file, start)}`,
            kind,
            from,
            targets,
          }),
        ),
      },
      null,
      1,
    )}\n`,
  )

console.log(JSON.stringify(result.changes))
console.log(`${result.files.size} files change`)
for (const problem of result.problems.slice(0, 20)) say(problem)
const { open, wrote, failed } = finish(result, {
  dryRun: options["dry-run"],
  write(files) {
    writeResult(root, state, files)
  },
})
if (open) say(`${result.problems.length} problems, ${result.undecided.length} undecided`)
if (!wrote) say("Nothing is written.")
if (failed) process.exitCode = 1
