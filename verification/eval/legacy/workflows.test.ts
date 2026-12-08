import { strict as assert } from "node:assert"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { evalRoot, repoRoot } from "../src/capabilities.ts"
import { CHAOS_RUNNERS, PAIR_RUNNER, STRESS_RUNNER } from "../src/layout.ts"
import { parseLegacyList, readLegacyLists } from "./lists.ts"

const WORKFLOWS = ".github/workflows"
const OLD_SCRIPTS = "verification/desktop/scripts/"
const ALIASES = /^(?:desktop|verify:desktop|test:e2e)(?::|$)/
const SCRIPTED_RUNNER = `${OLD_SCRIPTS}scripted-e2e.mjs`

function scriptedChecks(text: string): readonly string[] {
  const block = /^const checks = \[([\s\S]*?)^\]/m.exec(text)?.[1] ?? ""
  return [...block.matchAll(/\bname: "([^"]+)"/g)].map(
    (match) => `${OLD_SCRIPTS}${match[1]}.mjs`,
  )
}

type Run = {
  readonly workflow: string
  readonly path: string
  readonly only: readonly string[] | undefined
}

function commandLines(text: string): readonly string[] {
  return text
    .split(/\r?\n/)
    .filter((line) => !line.trimStart().startsWith("#"))
    .join("\n")
    .replace(/\\\n\s*/g, " ")
    .split("\n")
}

function runsIn(
  workflow: string,
  text: string,
  scripts: Readonly<Record<string, string>>,
): readonly Run[] {
  const runs: Run[] = []
  for (const line of commandLines(text)) {
    const only = /--only\s+(\S+)/.exec(line)?.[1]
    const kinds = only === undefined || /[$"']/.test(only) ? undefined : only.split(",")
    const add = (path: string) => runs.push({ workflow, path, only: kinds })
    for (const match of line.matchAll(/\bnode\s+(?:--test\s+)?(\S+\.m?[jt]s)\b/g))
      if (match[1].startsWith(OLD_SCRIPTS)) add(match[1])
    for (const match of line.matchAll(/\bpnpm\s+(?:run\s+)?([\w:-]+)/g)) {
      const name = match[1]
      if (!ALIASES.test(name) || !Object.hasOwn(scripts, name)) continue
      const target = /^node\s+(\S+)/.exec(scripts[name])?.[1]
      if (target !== undefined) add(target)
    }
  }
  return runs
}

function unlisted(
  runs: readonly Run[],
  lists: ReturnType<typeof readLegacyLists>,
  scripted: readonly string[],
): readonly string[] {
  const steps = new Set(
    lists.flatMap((list) => [...list.stress, ...list.nested, ...list.placeholders]),
  )
  const pair = new Set(lists.flatMap((list) => list.pair))
  const checks = new Set(lists.flatMap((list) => list.checks))
  const chaos = new Set<string>(lists.flatMap((list) => list.chaos))
  const chaosByPath = new Map<string, string>(
    Object.entries(CHAOS_RUNNERS).map(([name, runner]) => [runner.path, name]),
  )
  const problems: string[] = []
  for (const run of runs) {
    const where = `${run.workflow} runs ${run.path}`
    if (run.path === STRESS_RUNNER) {
      for (const kind of run.only ?? [])
        if (!steps.has(kind))
          problems.push(`${where} --only ${kind}: no legacy.json lists it`)
    } else if (run.path === PAIR_RUNNER) {
      for (const kind of run.only ?? [])
        if (!pair.has(kind))
          problems.push(`${where} --only ${kind}: no legacy.json pair lists it`)
    } else if (run.path === SCRIPTED_RUNNER) {
      for (const path of scripted)
        if (!checks.has(path))
          problems.push(`${where}, which runs ${path}: no legacy.json checks lists it`)
    } else if (chaosByPath.has(run.path)) {
      if (!chaos.has(chaosByPath.get(run.path) as string))
        problems.push(`${where}: no legacy.json chaos lists it`)
    } else if (!checks.has(run.path))
      problems.push(`${where}: no legacy.json checks lists it`)
  }
  return [...new Set(problems)]
}

test("every old runner, step and check a workflow runs is listed in some area's legacy.json", () => {
  const scripts = (
    JSON.parse(readFileSync(join(repoRoot, "package.json"), "utf8")) as {
      scripts: Record<string, string>
    }
  ).scripts
  const runs = readdirSync(join(repoRoot, WORKFLOWS))
    .filter((name) => /\.ya?ml$/.test(name))
    .flatMap((name) =>
      runsIn(name, readFileSync(join(repoRoot, WORKFLOWS, name), "utf8"), scripts),
    )
  const scripted = scriptedChecks(readFileSync(join(repoRoot, SCRIPTED_RUNNER), "utf8"))
  assert.ok(runs.some((run) => run.path === STRESS_RUNNER))
  assert.ok(scripted.length > 0, `no checks read from ${SCRIPTED_RUNNER}`)
  assert.deepEqual(unlisted(runs, readLegacyLists(evalRoot), scripted), [])
})

test("negative control: an unlisted step, check, alias or chaos runner is named", () => {
  const scripts = {
    "test:e2e:stress": `node ${STRESS_RUNNER}`,
    "desktop:smoke": "node scripts/desktop/native-window-smoke.mjs",
    "verify:desktop": `node ${OLD_SCRIPTS}run-all.mjs`,
    lint: "node scripts/ci-plan.mjs",
  }
  const runs = runsIn(
    "w.yml",
    [
      "      # node verification/desktop/scripts/commented.mjs",
      "      run: pnpm test:e2e:stress -- --only reply,newStep",
      `      run: node ${OLD_SCRIPTS}two-replica.mjs --only "$only"`,
      `      run: node --test ${OLD_SCRIPTS}lib/new.test.mjs`,
      `      run: node ${CHAOS_RUNNERS.enterprise.path} \\`,
      "          --waves 1",
      "      run: xvfb-run pnpm desktop:smoke && pnpm verify:desktop && pnpm lint",
      `      run: node ${SCRIPTED_RUNNER}`,
    ].join("\n"),
    scripts,
  )
  const lists = [
    parseLegacyList(
      JSON.stringify({
        area: "turns",
        stress: ["reply"],
        checks: ["scripts/desktop/native-window-smoke.mjs"],
      }),
      "turns/legacy.json",
    ),
  ]
  const scripted = scriptedChecks(
    'const checks = [\n  { name: "parent-stop", args: [] },\n]\nconst other = [{ name: "x" }]',
  )
  assert.deepEqual(scripted, [`${OLD_SCRIPTS}parent-stop.mjs`])
  assert.deepEqual(unlisted(runs, lists, scripted), [
    `w.yml runs ${STRESS_RUNNER} --only newStep: no legacy.json lists it`,
    `w.yml runs ${OLD_SCRIPTS}lib/new.test.mjs: no legacy.json checks lists it`,
    `w.yml runs ${CHAOS_RUNNERS.enterprise.path}: no legacy.json chaos lists it`,
    `w.yml runs ${OLD_SCRIPTS}run-all.mjs: no legacy.json checks lists it`,
    `w.yml runs ${SCRIPTED_RUNNER}, which runs ${OLD_SCRIPTS}parent-stop.mjs: no legacy.json checks lists it`,
  ])
})
