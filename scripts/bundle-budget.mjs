#!/usr/bin/env node
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { gzipSync } from "node:zlib"

const root = join(fileURLToPath(new URL(".", import.meta.url)), "..")

export function startupFiles(html) {
  const files = new Set()
  for (const tag of html.matchAll(/<(script|link)\b[^>]*>/g)) {
    const text = tag[0]
    const rel = /\brel="([^"]+)"/.exec(text)?.[1]
    if (tag[1] === "link" && rel !== "modulepreload" && rel !== "stylesheet") continue
    const url = /\b(?:src|href)="([^"]+)"/.exec(text)?.[1]
    if (!url || /^[a-z]+:/i.test(url)) continue
    files.add(url.replace(/^\.?\//, ""))
  }
  return [...files]
}

export function measurePage(dist, page) {
  const files = startupFiles(readFileSync(join(dist, page), "utf8"))
  const sizes = { js: { bytes: 0, gzip: 0 }, css: { bytes: 0, gzip: 0 } }
  for (const file of files) {
    const kind = file.endsWith(".css") ? "css" : file.endsWith(".js") ? "js" : null
    if (!kind) continue
    const bytes = readFileSync(join(dist, file))
    sizes[kind].bytes += bytes.length
    sizes[kind].gzip += gzipSync(bytes, { level: 9 }).length
  }
  return { files: files.length, ...sizes }
}

export function overBudget(measured, budget) {
  const over = []
  for (const [page, limits] of Object.entries(budget.pages)) {
    for (const [kind, limit] of Object.entries(limits)) {
      if (kind === "files") {
        const count = measured[page]?.files
        if (count === undefined) over.push(`${page}: no files measured`)
        else if (count > limit)
          over.push(
            `${page}: ${count} files before it runs, budget ${limit}: each is a request, and over HTTP/1.1 more of them cost round trips`,
          )
        continue
      }
      const size = measured[page]?.[kind]?.gzip
      if (size === undefined) over.push(`${page}: no ${kind} measured`)
      else if (size > limit)
        over.push(
          `${page}: ${kind} ${size} gzip bytes, budget ${limit} (+${size - limit})`,
        )
    }
  }
  return over
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const dist = process.argv[2] ?? join(root, "dist")
  const budget = JSON.parse(
    readFileSync(join(root, "scripts/bundle-budget.json"), "utf8"),
  )
  const measured = Object.fromEntries(
    Object.keys(budget.pages).map((page) => [page, measurePage(dist, page)]),
  )
  process.stdout.write(`${JSON.stringify(measured, null, 2)}\n`)
  const over = overBudget(measured, budget)
  if (over.length > 0) {
    process.stderr.write(
      `Startup bundle over budget:\n${over.map((line) => `  ${line}`).join("\n")}\n` +
        "Load the new code on demand (src/desktop/lazy) or, when the growth is intended, raise the budget in scripts/bundle-budget.json in the same change and say why in the pull request.\n",
    )
    process.exit(1)
  }
}
