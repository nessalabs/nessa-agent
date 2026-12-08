import { strict as assert } from "node:assert"
import { test } from "node:test"
import {
  casesOf,
  checkCommand,
  invocations,
  pairResults,
  placeholderCases,
  stressResults,
  wholeResult,
  type Outcome,
} from "./cases.ts"
import { PAIR_RUNNER, STRESS_RUNNER } from "../src/layout.ts"
import { parseLegacyList } from "./lists.ts"

const list = parseLegacyList(
  JSON.stringify({
    area: "enterprise",
    stress: ["orgLink", "sandboxEgress", "usageTab"],
    stressArgs: { sandboxEgress: ["--sandboxEgresses", "1"] },
    pair: ["leaderKill", "orgRetire"],
    checks: [
      "verification/desktop/scripts/aws-setup-shots.mjs",
      "scripts/agent-launch/pinned-agents.test.mjs",
    ],
    chaos: ["enterprise"],
    placeholders: ["egressLedger"],
  }),
  "enterprise/legacy.json",
)

const everything = new Set(["stress", "pair", "chaos", "checks"])
const all = () => true

function outcome(code: number | null, report?: unknown, output = ""): Outcome {
  return { code, signal: null, report, output, seconds: 6 }
}

test("stress kinds that share their arguments run in one stress invocation", () => {
  const stress = invocations(list, new Set(["stress"]), all)
  assert.deepEqual(
    stress.map((each) => [each.names, each.args]),
    [
      [
        ["orgLink", "usageTab"],
        [STRESS_RUNNER, "--only", "orgLink,usageTab"],
      ],
      [
        ["sandboxEgress"],
        [STRESS_RUNNER, "--only", "sandboxEgress", "--sandboxEgresses", "1"],
      ],
    ],
  )
  assert.ok(stress.every((each) => each.suite === "LEGACY-stress" && each.writesReport))
})

test("pair steps run in one pair invocation, chaos runners and checks one each", () => {
  const planned = invocations(list, everything, all)
  assert.deepEqual(
    planned.map((each) => [each.suite, each.names.length]),
    [
      ["LEGACY-stress", 2],
      ["LEGACY-stress", 1],
      ["LEGACY-pair", 2],
      ["LEGACY-chaos", 1],
      ["LEGACY-checks", 1],
      ["LEGACY-checks", 1],
    ],
  )
  assert.deepEqual(planned[2]?.args, [PAIR_RUNNER, "--only", "leaderKill,orgRetire"])
})

test("only the runners whose command line takes --evidence are given an evidence folder", () => {
  const conversation = parseLegacyList(
    JSON.stringify({ area: "turns", chaos: ["conversation"] }),
    "turns/legacy.json",
  )
  assert.deepEqual(
    [
      ...invocations(list, everything, all),
      ...invocations(conversation, everything, all),
    ].map((each) => [each.suite, each.names[0], each.takesEvidence]),
    [
      ["LEGACY-stress", "orgLink", true],
      ["LEGACY-stress", "sandboxEgress", true],
      ["LEGACY-pair", "leaderKill", false],
      ["LEGACY-chaos", "enterprise", false],
      ["LEGACY-checks", "verification/desktop/scripts/aws-setup-shots.mjs", false],
      ["LEGACY-checks", "scripts/agent-launch/pinned-agents.test.mjs", false],
      ["LEGACY-chaos", "conversation", true],
    ],
  )
})

test("--only and --kinds narrow what runs", () => {
  const planned = invocations(
    list,
    new Set(["stress", "pair"]),
    (name) => name === "orgRetire" || name === "usageTab",
  )
  assert.deepEqual(
    planned.map((each) => each.names),
    [["usageTab"], ["orgRetire"]],
  )
})

test("a check runs by its kind of file", () => {
  assert.deepEqual(checkCommand("a/b.test.mjs").args, ["--test", "a/b.test.mjs"])
  assert.deepEqual(checkCommand("verification/b.mjs").args, ["verification/b.mjs"])
  assert.deepEqual(checkCommand("scripts/smoke-auth.mjs").args, [
    "--import",
    "tsx",
    "scripts/smoke-auth.mjs",
  ])
  assert.deepEqual(checkCommand("scripts/smoke-windows-private-files.ts").args, [
    "--import",
    "tsx",
    "scripts/smoke-windows-private-files.ts",
  ])
  assert.deepEqual(checkCommand("a/b.sh"), { command: "bash", args: ["a/b.sh"] })
  assert.deepEqual(checkCommand("a/b.py"), {
    command: "python3",
    args: ["-m", "pytest", "a/b.py"],
  })
  assert.deepEqual(checkCommand("a/b.swift"), { command: "swift", args: ["a/b.swift"] })
  assert.throws(() => checkCommand("a/b.rb"), /no command/)
})

test("each stress kind takes the results named for it", () => {
  const report = {
    results: [
      { name: "000 orgLink", ok: true, failures: [] },
      { name: "001 usageTab", ok: false, failures: ["the tab stayed empty"] },
      { name: "002 usageTab", ok: true, failures: [] },
      { name: "background", ok: true, failures: [] },
    ],
  }
  const results = stressResults(
    ["orgLink", "usageTab", "sandboxEgress"],
    outcome(1, report),
  )
  assert.deepEqual(results.get("orgLink"), { status: "passed" })
  assert.deepEqual(results.get("usageTab"), {
    status: "failed",
    message: "1 of 2 did not hold",
    detail: "001 usageTab\nthe tab stayed empty",
  })
  assert.equal(results.get("sandboxEgress")?.status, "failed")
})

test("a stress step after a stop is not run, and a broken run fails the steps that held", () => {
  const stopped = stressResults(
    ["orgLink"],
    outcome(1, {
      results: [
        {
          name: "004 orgLink codex",
          ok: false,
          cannotRun: true,
          error: "not run: 003 x did not hold",
        },
      ],
    }),
  )
  assert.deepEqual(stopped.get("orgLink"), {
    status: "unknown",
    reason: "could not run: not run: 003 x did not hold",
  })
  const around = stressResults(
    ["orgLink"],
    outcome(1, {
      results: [
        { name: "000 orgLink", ok: true },
        { name: "at rest", ok: false, failures: ["a turn was left running"] },
      ],
    }),
  )
  assert.deepEqual(around.get("orgLink"), {
    status: "failed",
    message: "the run around it did not hold: at rest",
    detail: "at rest\na turn was left running",
  })
})

test("a kind whose every step was skipped is unknown, not passed; negative control: a step that held passes", () => {
  const skipped = stressResults(
    ["orgLink", "usageTab"],
    outcome(0, {
      results: [
        { name: "000 orgLink", skipped: "dev server only", failures: [] },
        { name: "001 orgLink codex", skipped: true, failures: [] },
        { name: "002 usageTab", skipped: true, failures: [] },
        { name: "003 usageTab", ok: true, failures: [] },
        { name: "background", skipped: "dev server only" },
      ],
    }),
  )
  assert.deepEqual(skipped.get("orgLink"), {
    status: "unknown",
    reason: "skipped: dev server only; 001 orgLink codex",
  })
  assert.deepEqual(skipped.get("usageTab"), { status: "passed" })
})

test("steps numbered from 1000 on are still read as steps of their kind", () => {
  const results = stressResults(
    ["orgLink"],
    outcome(1, {
      results: [
        { name: "999 orgLink", ok: true, failures: [] },
        { name: "1000 orgLink", ok: false, failures: ["broke late"] },
      ],
    }),
  )
  assert.deepEqual(results.get("orgLink"), {
    status: "failed",
    message: "1 of 2 did not hold",
    detail: "1000 orgLink\nbroke late",
  })
})

test("a stress runner that could not run, or wrote nothing, says so for every kind", () => {
  assert.deepEqual(stressResults(["a"], outcome(2)).get("a"), {
    status: "unknown",
    reason: "could not run",
  })
  assert.deepEqual(stressResults(["a"], outcome(0)).get("a"), {
    status: "failed",
    message: "the stress runner wrote no report",
  })
  assert.equal(
    stressResults(["a"], outcome(1, undefined, "boom")).get("a")?.status,
    "failed",
  )
  assert.equal(
    stressResults(["a"], outcome(null, undefined, "spawn node ENOENT")).get("a")?.status,
    "unknown",
  )
  assert.deepEqual(
    stressResults(["a"], { ...outcome(null), signal: "SIGKILL" }).get("a"),
    {
      status: "failed",
      message: "killed by SIGKILL",
      detail: "",
    },
  )
})

test("a pair step holds only when every round held", () => {
  const report = {
    steps: [
      { kind: "leaderKill", round: 0, held: true },
      { kind: "leaderKill", round: 1, held: false },
      { kind: "orgRetire", round: 0, held: true },
    ],
    failures: ["leaderKill: the turn was lost"],
  }
  const results = pairResults(
    ["leaderKill", "orgRetire", "tenancyRace"],
    outcome(1, report),
  )
  assert.deepEqual(results.get("leaderKill"), {
    status: "failed",
    message: "1 of 2 rounds did not hold",
    detail: "leaderKill: the turn was lost",
  })
  assert.deepEqual(results.get("orgRetire"), { status: "passed" })
  assert.equal(results.get("tenancyRace")?.status, "failed")
  assert.deepEqual(
    pairResults(
      ["orgRetire"],
      outcome(2, { steps: [], failures: [], notRun: "no Postgres URL" }),
    ).get("orgRetire"),
    {
      status: "unknown",
      reason: "could not run: no Postgres URL",
    },
  )
})

test("a chaos runner or check is one case read from its exit and failures", () => {
  assert.deepEqual(wholeResult(outcome(0)), { status: "passed" })
  assert.deepEqual(wholeResult(outcome(2)), {
    status: "unknown",
    reason: "could not run",
  })
  assert.deepEqual(
    wholeResult(outcome(1, { failures: ["wave 1 leaderKill: lost"] }, "log")),
    {
      status: "failed",
      message: "exited 1",
      detail: "wave 1 leaderKill: lost",
    },
  )
})

test("cases carry the legacy suite, the area and no rule tag", () => {
  const [pair] = invocations(list, new Set(["pair"]), all)
  assert.ok(pair)
  const cases = casesOf(
    "enterprise",
    pair,
    outcome(0, {
      steps: [
        { kind: "leaderKill", held: true },
        { kind: "orgRetire", held: true },
      ],
    }),
  )
  assert.deepEqual(cases, [
    {
      suite: "LEGACY-pair",
      classname: "legacy.enterprise",
      title: "leaderKill",
      seconds: 3,
      result: { status: "passed" },
    },
    {
      suite: "LEGACY-pair",
      classname: "legacy.enterprise",
      title: "orgRetire",
      seconds: 3,
      result: { status: "passed" },
    },
  ])
})

test("a placeholder is reported as not built, never as a pass", () => {
  assert.deepEqual(placeholderCases(list, all), [
    {
      suite: "LEGACY-stress",
      classname: "legacy.enterprise",
      title: "egressLedger",
      seconds: 0,
      result: { status: "unknown", reason: "placeholder: not built" },
    },
  ])
})
