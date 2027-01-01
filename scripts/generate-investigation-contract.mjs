#!/usr/bin/env node
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { parseRustIntConst } from "./generate-live-docs-limits.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const record = resolve(root, "crates/nessa-chat-artifacts/src/investigation.rs")
const search = resolve(root, "crates/nessa-artifacts-core/src/investigation.rs")
const output = resolve(
  root,
  "src/desktop/workspace/model/investigation/generated/contract.ts",
)

const limits = {
  bytes: "MAX_INVESTIGATION_BYTES",
  claims: "MAX_CLAIMS",
  evidence: "MAX_EVIDENCE",
  items: "MAX_ITEMS",
  rows: "MAX_ROWS",
  cells: "MAX_CELLS",
  line: "MAX_LINE",
  text: "MAX_TEXT",
  quote: "MAX_QUOTE",
  label: "MAX_LABEL",
  claimId: "MAX_CLAIM_ID",
  path: "MAX_PATH",
  url: "MAX_URL",
}

const vocabularies = {
  states: "State",
  evidenceKinds: "EvidenceKind",
  ties: "Tie",
  touches: "Touches",
  unseens: "Unseen",
  helps: "Helps",
  wents: "Went",
}

function wordsOf(source, name) {
  const body = new RegExp(`^words_of!\\(${name} \\{([^}]*)\\}\\);`, "m").exec(source)?.[1]
  const words = body?.match(/"[^"]+"/g)
  if (!words) throw new Error(`no words_of!(${name}) in ${record}`)
  return words.join(", ")
}

export function renderInvestigationContract() {
  const source = readFileSync(record, "utf8")
  const format = /pub const INVESTIGATION_FORMAT: &str = ("[^"]+");/.exec(source)?.[1]
  if (format === undefined) throw new Error(`no INVESTIGATION_FORMAT in ${record}`)
  const around = parseRustIntConst(readFileSync(search, "utf8"), "LINES_AROUND")
  return [
    `export const investigationFormat = ${format}`,
    "",
    "export const investigationLimits = {",
    ...Object.entries(limits).map(
      ([name, constant]) => `  ${name}: ${parseRustIntConst(source, constant)},`,
    ),
    `  linesAround: ${around},`,
    "} as const",
    "",
    ...Object.entries(vocabularies).map(
      ([name, type]) => `export const ${name} = [${wordsOf(source, type)}] as const`,
    ),
    "",
  ].join("\n")
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  mkdirSync(dirname(output), { recursive: true })
  writeFileSync(output, renderInvestigationContract(), "utf8")
}
