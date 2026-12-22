#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"
import { section } from "./visual-review/check.mjs"

export const SECTION = "## What we missed"
const PREFIX = "miss:"
const SHIPPED = "shipped"
const REVIEW_BOTS = ["chatgpt-codex-connector[bot]", "coderabbitai[bot]"]
const ENTRY = /^- \*\*([^*]+)\*\* \(([^),]+)(?:, ?([^)]+))?\): \S/
const COMMIT = /^`?[0-9a-f]{7,40}`?$/i
const NONE = /^None(?:: (.*\w.*)|\.)?$/
const PULL = /^#\d+$/

function column(own, title) {
  const table = own.slice(own.indexOf(`\n| ${title} |`) + 1).split("\n\n")[0]
  const names = [...table.matchAll(/^\| `([a-z]+)` \|/gm)].map((match) => match[1])
  if (!table.startsWith(`| ${title} |`) || !names.length)
    throw new Error(`CODING_STANDARDS.md has no "${title}" table under What we missed`)
  return names
}

export function vocabularyIn(standards) {
  const from = standards.indexOf("\n### What we missed\n")
  const rest = from === -1 ? "" : standards.slice(from + 1)
  const next = rest.search(/\n#{2,3} /)
  const own = next === -1 ? rest : rest.slice(0, next)
  return { classes: column(own, "Class"), finders: column(own, "Who found it") }
}

function entryFailure(line, { classes, finders }) {
  const match = ENTRY.exec(line)
  if (!match)
    return `"${line}" is not "- **class** (who found it, commit): what was missed"`
  const [, name, finder, source] = match
  if (!classes.includes(name))
    return `"${name}" is not a class; use one of ${classes.join(", ")}`
  if (!finders.includes(finder))
    return `"${finder}" is not who found it; use one of ${finders.join(", ")}`
  if (finder === SHIPPED)
    return source === undefined || PULL.test(source)
      ? null
      : `"${line}" needs the pull request that brought the bug in, like (shipped, #2233)`
  return COMMIT.test(source ?? "")
    ? null
    : `"${line}" needs the commit that fixes it, like (${finder}, 9f1a51e)`
}

export function readMisses(body, vocabulary, reviewed) {
  const found = section(body, SECTION)
  if (found === null)
    return { labels: null, failures: [`the description has no "${SECTION}" section`] }
  const lines = found
    .split("\n")
    .map((line) => line.trimEnd())
    .filter((line) => /^\S/.test(line))
  if (!lines.length)
    return {
      labels: null,
      failures: [`"${SECTION}" needs its list, or "None" when nothing was found`],
    }
  const none = lines.length === 1 && NONE.exec(lines[0])
  if (none)
    return {
      labels: [],
      failures:
        reviewed && !none[1]
          ? [
              `a review bot commented, so list what it caught, or write "None: <why>" if every comment was rejected`,
            ]
          : [],
    }
  const failures = lines.map((line) => entryFailure(line, vocabulary)).filter(Boolean)
  if (failures.length) return { labels: null, failures }
  const names = lines.flatMap((line) => {
    const [, name, finder] = ENTRY.exec(line)
    return finder === SHIPPED ? [name, SHIPPED] : [name]
  })
  return { labels: [...new Set(names)].map((name) => PREFIX + name), failures }
}

export function labelChanges(current, wanted) {
  return {
    add: wanted.filter((label) => !current.includes(label)),
    remove: current.filter(
      (label) => label.startsWith(PREFIX) && !wanted.includes(label),
    ),
  }
}

function api(path, args = [], goneIsDone = false) {
  const result = spawnSync("gh", ["api", path, ...args], { encoding: "utf8" })
  if (goneIsDone && /HTTP 404/.test(result.stderr)) return ""
  if (result.status !== 0)
    throw new Error(result.stderr?.trim() || `gh api ${path} failed`)
  return result.stdout
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const { REPO, PR } = process.env
  if (!REPO || !PR) {
    console.error("REPO and PR must name the repository and the pull request number")
    process.exit(2)
  }
  const pull = JSON.parse(api(`repos/${REPO}/pulls/${PR}`))
  const commenters = api(`repos/${REPO}/pulls/${PR}/comments?per_page=100`, [
    "--paginate",
    "--jq",
    ".[].user.login",
  ]).split("\n")
  const vocabulary = vocabularyIn(readFileSync("CODING_STANDARDS.md", "utf8"))
  const reviewed = commenters.some((login) => REVIEW_BOTS.includes(login))
  const { labels, failures } = readMisses(pull.body, vocabulary, reviewed)
  if (labels && pull.head.repo?.full_name === REPO) {
    const current = pull.labels.map((label) => label.name)
    const { add, remove } = labelChanges(current, labels)
    if (add.length)
      api(
        `repos/${REPO}/issues/${PR}/labels`,
        add.flatMap((label) => ["-f", `labels[]=${label}`]),
      )
    for (const label of remove)
      api(
        `repos/${REPO}/issues/${PR}/labels/${encodeURIComponent(label)}`,
        ["-X", "DELETE"],
        true,
      )
  }
  for (const failure of failures) console.error(`what we missed: ${failure}`)
  if (failures.length) {
    console.error("See CODING_STANDARDS.md, What we missed.")
    process.exit(1)
  }
  console.error("what we missed: held")
}
