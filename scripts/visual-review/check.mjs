#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { pathToFileURL } from "node:url"
import { isUiSource } from "./ui-sources.mjs"

export const SECTION = "## Looks like the app"
const VERDICT = /^\*\*Verdict:\*\*\s*clean\b/im
const IMAGE = /!\[[^\]]*\]\([^)]+\)|<img\s[^>]*src=/i

export function section(body) {
  const text = (body ?? "").replace(/\r\n/g, "\n").replace(/<!--[\s\S]*?-->/g, "")
  const heading = /^## Looks like the app[ \t]*$/m.exec(text)
  if (!heading) return null
  const rest = text.slice(heading.index + heading[0].length)
  const next = rest.search(/\n## /)
  return next === -1 ? rest : rest.slice(0, next)
}

export function reviewFailures(changed, body) {
  const ui = changed.filter(isUiSource)
  if (!ui.length) return []
  const found = section(body)
  const why = `it changes what a person sees (${ui.slice(0, 3).join(", ")}${ui.length > 3 ? ", …" : ""})`
  if (found === null) return [`the description has no "${SECTION}" section, and ${why}`]
  return [
    ...(IMAGE.test(found) ? [] : [`"${SECTION}" shows no screenshot, and ${why}`]),
    ...(VERDICT.test(found)
      ? []
      : [
          `"${SECTION}" has no "**Verdict:** clean" line from the visual coherence review, and ${why}`,
        ]),
  ]
}

function changedFiles(base, head) {
  const result = spawnSync(
    "git",
    ["diff", "--name-only", "--no-renames", `${base}...${head}`],
    {
      encoding: "utf8",
    },
  )
  if (result.status !== 0) throw new Error(result.stderr.trim() || "git diff failed")
  return result.stdout.split("\n").filter(Boolean)
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const { BASE, HEAD, BODY } = process.env
  if (!BASE || !HEAD) {
    console.error("BASE and HEAD must name the pull request's base and head commits")
    process.exit(2)
  }
  const failures = reviewFailures(changedFiles(BASE, HEAD), BODY)
  for (const failure of failures) console.error(`visual review: ${failure}`)
  if (failures.length) {
    console.error("See CODING_STANDARDS.md, Visual coherence review.")
    process.exit(1)
  }
  console.error("visual review: held")
}
