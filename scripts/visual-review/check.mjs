#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { pathToFileURL } from "node:url"
import { isUiSource } from "./ui-sources.mjs"

export const SECTION = "## Looks like the app"
const CLEAN = /^\*\*Verdict:\*\*[ \t]*clean[ \t]*(\(round \d+\))?[ \t]*$/im
const UNSEEN = /^\*\*Verdict:\*\*[ \t]*no visible change[ \t]*[:,—-][ \t]*\S.*$/im
const REVIEWED = /^\*\*Reviewed head:\*\*[ \t]*`?([0-9a-f]{7,40})`?[ \t]*$/gim
const IMAGE = /!\[[^\]]*\]\([^)]+\)|<img\s[^>]*src=/i

export function section(body) {
  const text = (body ?? "")
    .replace(/\r\n/g, "\n")
    .replace(/<!--[\s\S]*?(-->|$)/g, "")
    .replace(/^(```|~~~)[\s\S]*?(^\1|(?![\s\S]))/gm, "")
  const heading = /^## Looks like the app\b.*$/m.exec(text)
  if (!heading) return null
  const rest = text.slice(heading.index + heading[0].length)
  const next = rest.search(/\n## /)
  return next === -1 ? rest : rest.slice(0, next)
}

export function reviewedHeadFailures(found, head) {
  const reviewed = [...found.matchAll(REVIEWED)].map((match) => match[1].toLowerCase())
  if (reviewed.length !== 1)
    return [
      `"${SECTION}" needs exactly one "**Reviewed head:** <commit>" line naming the commit the review looked at; it has ${reviewed.length}`,
    ]
  return head.toLowerCase().startsWith(reviewed[0])
    ? []
    : [
        `the review covers ${reviewed[0]}, not the head ${head.slice(0, 12)}: run the visual coherence review again on the head and update the section`,
      ]
}

export function reviewFailures(changed, body, head) {
  const ui = changed.filter(isUiSource)
  if (!ui.length) return []
  const found = section(body)
  const why = `it changes what a person sees (${ui.slice(0, 3).join(", ")}${ui.length > 3 ? ", …" : ""})`
  if (found === null) return [`the description has no "${SECTION}" section, and ${why}`]
  const verdicts = found.match(/^\*\*Verdict:\*\*/gim) ?? []
  if (verdicts.length > 1)
    return [
      `"${SECTION}" has ${verdicts.length} verdict lines; keep the last review's one`,
    ]
  const stale = reviewedHeadFailures(found, head)
  if (UNSEEN.test(found)) return stale
  return [
    ...stale,
    ...(IMAGE.test(found) ? [] : [`"${SECTION}" shows no screenshot, and ${why}`]),
    ...(CLEAN.test(found)
      ? []
      : [
          `"${SECTION}" has no "**Verdict:** clean" line from the visual coherence review (or "**Verdict:** no visible change: <why>"), and ${why}`,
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
  const failures = reviewFailures(changedFiles(BASE, HEAD), BODY, HEAD)
  for (const failure of failures) console.error(`visual review: ${failure}`)
  if (failures.length) {
    console.error("See CODING_STANDARDS.md, Visual coherence review.")
    process.exit(1)
  }
  console.error("visual review: held")
}
