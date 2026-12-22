#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"
import { section } from "./visual-review/check.mjs"

export const SECTION = "## What we missed"
const PREFIX = "miss:"
const SHIPPED = "shipped"
const FINDERS = ["codex", "coderabbit", "agent", "ci", "person"]
const REVIEW_BOTS = ["chatgpt-codex-connector[bot]", "coderabbitai[bot]"]
const ENTRY = /^- \*\*([^*]+)\*\* \(([^),]+)(?:, ([^)]+))?\): \S/
const COMMIT = /^`?[0-9a-f]{7,40}`?$/i
const PULL = /^#\d+$/

export function classesIn(standards) {
  const from = standards.indexOf("\n### What we missed\n")
  const rest = from === -1 ? "" : standards.slice(from + 1)
  const next = rest.slice(1).search(/\n#{2,3} /)
  const own = next === -1 ? rest : rest.slice(0, next + 1)
  const classes = [...own.matchAll(/^\| `([a-z]+)` \|/gm)].map((match) => match[1])
  if (!classes.length)
    throw new Error("CODING_STANDARDS.md has no class table under What we missed")
  return classes
}

function entryFailure(line, classes) {
  const match = ENTRY.exec(line)
  if (!match)
    return `"${line}" is not "- **class** (who found it, commit): what was missed"`
  const [, name, finder, source] = match
  if (!classes.includes(name))
    return `"${name}" is not a class; use one of ${classes.join(", ")}`
  if (finder === SHIPPED)
    return source === undefined || PULL.test(source)
      ? null
      : `"${line}" needs the pull request that brought the bug in, like (shipped, #2233)`
  if (!FINDERS.includes(finder))
    return `"${finder}" is not who found it; use one of ${[...FINDERS, SHIPPED].join(", ")}`
  return COMMIT.test(source ?? "")
    ? null
    : `"${line}" needs the commit that fixes it, like (${finder}, 9f1a51e)`
}

export function readMisses(body, classes, reviewed) {
  const found = section(body, SECTION)
  if (found === null)
    return { labels: null, failures: [`the description has no "${SECTION}" section`] }
  const lines = found
    .split("\n")
    .map((line) => line.trimEnd())
    .filter(Boolean)
  const items = lines.filter((line) => /^\s*[-*+] /.test(line))
  if (!items.length) {
    const none = /^None(?:: (\S.*))?\.?$/.exec(lines[0] ?? "")
    if (!none)
      return {
        labels: null,
        failures: [`"${SECTION}" needs its list, or "None" when nothing was found`],
      }
    const unexplained = reviewed && !none[1]
    return {
      labels: [],
      failures: unexplained
        ? [
            `a review bot commented, so list what it caught, or write "None: <why>" if every comment was rejected`,
          ]
        : [],
    }
  }
  const failures = items.map((line) => entryFailure(line, classes)).filter(Boolean)
  if (failures.length) return { labels: null, failures }
  const entries = items.map((line) => ENTRY.exec(line))
  const names = entries.flatMap(([, name, finder]) =>
    finder === SHIPPED ? [name, SHIPPED] : [name],
  )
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

function api(path, args = []) {
  const result = spawnSync("gh", ["api", path, ...args], { encoding: "utf8" })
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
  const classes = classesIn(readFileSync("CODING_STANDARDS.md", "utf8"))
  const reviewed = commenters.some((login) => REVIEW_BOTS.includes(login))
  const { labels, failures } = readMisses(pull.body, classes, reviewed)
  if (labels && pull.head.repo?.full_name === REPO) {
    const current = pull.labels.map((label) => label.name)
    const { add, remove } = labelChanges(current, labels)
    if (add.length)
      api(
        `repos/${REPO}/issues/${PR}/labels`,
        add.flatMap((label) => ["-f", `labels[]=${label}`]),
      )
    for (const label of remove)
      api(`repos/${REPO}/issues/${PR}/labels/${encodeURIComponent(label)}`, [
        "-X",
        "DELETE",
      ])
  }
  for (const failure of failures) console.error(`what we missed: ${failure}`)
  if (failures.length) {
    console.error("See CODING_STANDARDS.md, What we missed.")
    process.exit(1)
  }
  console.error("what we missed: held")
}
