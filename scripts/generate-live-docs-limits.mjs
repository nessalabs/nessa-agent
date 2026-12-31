#!/usr/bin/env node
import { readFileSync, writeFileSync, mkdirSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const binarySyncPath = resolve(root, "crates/nessa-docs-core/src/binary_sync.rs")
const commentsPath = resolve(root, "crates/nessa-artifacts/src/domain/comments.rs")
const outputPath = resolve(
  root,
  "src/desktop/live-docs/adapters/generated/protocol-limits.ts",
)

export function parseRustIntConst(source, name) {
  const match = source.match(
    new RegExp(`pub\\s+const\\s+${name}:\\s*(?:u8|usize)\\s*=\\s*([^;]+);`),
  )
  if (!match) {
    throw new Error(`Missing Rust constant ${name}`)
  }
  const expr = match[1].replace(/_/g, "").trim()
  if (!/^[0-9\s*]+$/.test(expr)) {
    throw new Error(`Unsupported constant expression for ${name}: ${expr}`)
  }
  return expr
    .split("*")
    .map((part) => Number.parseInt(part.trim(), 10))
    .reduce((acc, n) => acc * n, 1)
}

export function renderLiveDocsLimits() {
  const binarySyncSrc = readFileSync(binarySyncPath, "utf8")
  const commentsSrc = readFileSync(commentsPath, "utf8")
  const frameVersion = parseRustIntConst(binarySyncSrc, "FRAME_VERSION")
  const maxDocIdBytes = parseRustIntConst(binarySyncSrc, "MAX_DOC_ID_BYTES")
  const maxFramePayload = parseRustIntConst(binarySyncSrc, "MAX_FRAME_PAYLOAD")
  const maxRelposBytes = parseRustIntConst(commentsSrc, "MAX_RELPOS_BYTES")
  return [
    `export const FRAME_VERSION = ${frameVersion}`,
    `export const MAX_DOC_ID_BYTES = ${maxDocIdBytes}`,
    `export const MAX_FRAME_PAYLOAD = ${maxFramePayload}`,
    `export const MAX_RELPOS_BYTES = ${maxRelposBytes}`,
    "",
  ].join("\n")
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const expected = renderLiveDocsLimits()
  if (process.argv.includes("--check")) {
    const actual = readFileSync(outputPath, "utf8")
    if (actual !== expected) {
      console.error(
        "src/desktop/live-docs/adapters/generated/protocol-limits.ts is out of date. Run: node scripts/generate-live-docs-limits.mjs",
      )
      process.exit(1)
    }
  } else {
    mkdirSync(dirname(outputPath), { recursive: true })
    writeFileSync(outputPath, expected, "utf8")
  }
}
