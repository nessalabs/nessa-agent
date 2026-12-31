#!/usr/bin/env node
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { parseRustIntConst } from "./generate-live-docs-limits.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const owner = resolve(root, "crates/nessa-away/src/domain/setup.rs")
const output = resolve(root, "src/desktop/settings/model/generated/setup-limits.ts")

export function renderSetupLimits() {
  const source = readFileSync(owner, "utf8")
  return [
    `export const MOST_COMMANDS = ${parseRustIntConst(source, "MOST_COMMANDS")}`,
    `export const LONGEST_COMMAND_BYTES = ${parseRustIntConst(source, "LONGEST_COMMAND")}`,
    "",
  ].join("\n")
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  mkdirSync(dirname(output), { recursive: true })
  writeFileSync(output, renderSetupLimits(), "utf8")
}
