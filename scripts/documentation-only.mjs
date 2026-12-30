#!/usr/bin/env node
import { pathToFileURL } from "node:url"

export function inertPath(path) {
  return path.endsWith(".md") && !READ_BY_RUST.has(path)
}

export const READ_BY_RUST = new Set([
  "design/features/gateway/running-services.md",
  "docs/guides/embed-an-agent.md",
  "docs/limits.md",
])

export function documentationOnly(paths) {
  const changed = paths.map((path) => path.trim()).filter((path) => path.length > 0)
  if (changed.length === 0) return false
  return changed.every(inertPath)
}

async function readPaths(stream) {
  let text = ""
  stream.setEncoding("utf8")
  for await (const chunk of stream) text += chunk
  return text.split("\n")
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const paths = await readPaths(process.stdin)
  process.stdout.write(documentationOnly(paths) ? "true" : "false")
}
