import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { readdirSync, readFileSync } from "node:fs"
import test from "node:test"

import { githubOutput, planChange } from "./ci-plan.mjs"
import { ALWAYS_RUN, PLANNED_SKIPS, evaluateChecks } from "./ci-result.mjs"

function needs(code, jobs, plan = {}) {
  return {
    changes: { result: "success", outputs: { code, ...plan } },
    ...Object.fromEntries(
      Object.entries(jobs).map(([job, result]) => [job, { result, outputs: {} }]),
    ),
  }
}

const REQUIRED = [
  "changes",
  "conversation-checks",
  "eval-programs",
  "evals",
  "frontend",
  "gateway-contract",
  "linux-desktop",
  "linux-tests",
  "live-world",
  "macos-rust-tests",
  "macos-tests",
  "sdk-domain-coverage",
  "state-models",
  "windows-compile",
  "workflows",
]
const AGGREGATES = ["pr-fast-checks", "required-checks", "every-check"]

const compileJobs = {
  workflows: "success",
  "gateway-contract": "success",
  frontend: "success",
  "eval-programs": "success",
  "live-world": "success",
  "linux-tests": "success",
  "macos-tests": "success",
  "macos-rust-tests": "success",
  "windows-compile": "success",
  evals: "success",
  "linux-desktop": "success",
  "local-auth": "success",
  "windows-server-tests": "success",
  "sdk-domain-coverage": "success",
}

test("a code change passes only when every owned job ran and passed", () => {
  assert.equal(evaluateChecks(needs("true", compileJobs)).ok, true)
})

test("a skipped compile job fails a code change", () => {
  const result = evaluateChecks(
    needs("true", { ...compileJobs, "sdk-domain-coverage": "skipped" }),
  )
  assert.equal(result.ok, false)
  assert.deepEqual(result.failures, [
    {
      job: "sdk-domain-coverage",
      result: "skipped",
      reason: "a code change requires this job to run and pass",
    },
  ])
})

test("a documentation-only change may skip compile jobs and nothing else", () => {
  const skipped = Object.fromEntries(
    Object.keys(compileJobs).map((job) => [
      job,
      job === "workflows" ? "success" : "skipped",
    ]),
  )
  assert.equal(evaluateChecks(needs("false", skipped)).ok, true)

  const workflowsSkipped = evaluateChecks(
    needs("false", { ...skipped, workflows: "skipped" }),
  )
  assert.equal(workflowsSkipped.ok, false)
  assert.equal(workflowsSkipped.failures[0].job, "workflows")

  const compileFailed = evaluateChecks(
    needs("false", { ...skipped, "local-auth": "failure" }),
  )
  assert.equal(compileFailed.ok, false)
  assert.equal(compileFailed.failures[0].job, "local-auth")
})

test("a missing or failed classification fails closed", () => {
  assert.equal(evaluateChecks({ workflows: { result: "success" } }).ok, false)
  assert.equal(
    evaluateChecks({
      changes: { result: "failure", outputs: {} },
      workflows: { result: "success" },
    }).ok,
    false,
  )
  assert.equal(evaluateChecks(needs(undefined, compileJobs)).ok, false)
  assert.equal(evaluateChecks(needs(true, compileJobs)).ok, false)
  for (const value of [null, [], "needs"]) assert.equal(evaluateChecks(value).ok, false)
})

test("the process prints the result on stdout and exits non-zero on failure", () => {
  const passed = spawnSync(process.execPath, ["scripts/ci-result.mjs"], {
    cwd: new URL("..", import.meta.url),
    env: { ...process.env, NEEDS: JSON.stringify(needs("true", compileJobs)) },
    encoding: "utf8",
  })
  assert.equal(passed.status, 0)
  assert.equal(JSON.parse(passed.stdout).ok, true)
  assert.equal(passed.stderr, "")

  const failed = spawnSync(process.execPath, ["scripts/ci-result.mjs"], {
    cwd: new URL("..", import.meta.url),
    env: {
      ...process.env,
      NEEDS: JSON.stringify(needs("true", { ...compileJobs, "local-auth": "failure" })),
    },
    encoding: "utf8",
  })
  assert.equal(failed.status, 1)
  assert.equal(JSON.parse(failed.stdout).ok, false)
  assert.match(failed.stderr, /^local-auth: failure: /)

  const unreadable = spawnSync(process.execPath, ["scripts/ci-result.mjs"], {
    cwd: new URL("..", import.meta.url),
    env: { ...process.env, NEEDS: "{" },
    encoding: "utf8",
  })
  assert.equal(unreadable.status, 1)
  assert.equal(JSON.parse(unreadable.stdout).ok, false)
})

function jobBlocks(workflow) {
  const body = workflow.slice(workflow.search(/^jobs:\r?\n/m))
  const ids = [...body.matchAll(/^  ([a-z][a-z0-9-]*):\r?$/gm)]
  return ids.map((match, index) => ({
    id: match[1],
    text: body.slice(
      match.index,
      index + 1 < ids.length ? ids[index + 1].index : body.length,
    ),
  }))
}

function neededJobs(block) {
  return [...block.text.matchAll(/^\s+- ([a-z0-9-]+)\r?$/gm)].map((match) => match[1])
}

test("a merge waits for every job that can find a break in what we ship", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const required = jobBlocks(workflow).find((block) => block.id === "required-checks")
  assert.match(required.text, /name: Required checks passed\r?\n/)
  assert.match(required.text, /always\(\) && !cancelled\(\)/)
  assert.match(required.text, /node scripts\/ci-result\.mjs/)
  assert.deepEqual(neededJobs(required).toSorted(), REQUIRED)
  const others = jobBlocks(workflow)
    .map((block) => block.id)
    .filter((id) => !AGGREGATES.includes(id) && !REQUIRED.includes(id))
  assert.deepEqual(others.toSorted(), [
    "local-auth",
    "model-controls",
    "windows-server-tests",
  ])
})

test("the tests of the model checks may be skipped only when no model changed", () => {
  const run = (controls, result) =>
    evaluateChecks({
      ...needs("true", compileJobs),
      "state-models": { result: "success", outputs: { controls } },
      "model-controls": { result },
    }).ok
  assert.equal(run("false", "skipped"), true)
  assert.equal(run("true", "skipped"), false)
  assert.equal(run(undefined, "skipped"), false)
  assert.equal(run("false", "failure"), false)
  assert.equal(run("true", "success"), true)
})

test("Linux and macOS run the platform legs' own steps", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const blocks = jobBlocks(workflow)
  const text = (id) => blocks.find((block) => block.id === id).text
  assert.match(text("local-auth"), /^ {4}steps: &platform-steps\r?$/m)
  for (const id of ["linux-tests", "macos-tests"]) {
    assert.match(text(id), /^ {4}steps: \*platform-steps\r?$/m)
    assert.match(
      text(id),
      /if: \$\{\{ !cancelled\(\) && needs\.changes\.outputs\.code != 'false' \}\}/,
    )
  }
})

test("a failed step does not hide the checks after it", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  ).replace(/\r\n/g, "\n")
  const setup = {
    "gateway-contract": ["uses"],
    frontend: [
      "uses",
      "name: Fetch the base branch for the old-places comparison",
      "name: Plan TypeScript test scope",
      "name: Run the frontend static checks",
    ],
    "local-auth": [
      "uses",
      "name: Keep Windows test files on the workspace drive",
      "name: Install optional desktop measurement dependencies",
      "name: Install the optional desktop measurement browser",
      "name: Record the desktop measurement host",
      "name: Measure the desktop frame budget on Mac",
    ],
    "state-models": ["uses", "id: scope", "name: Build the checker"],
    "conversation-checks": [
      "uses",
      "id: eval-world",
      "name: Keep the evidence of a failed run",
    ],
    evals: ["uses", "id: eval-world", "name: Keep the evidence of a failed run"],
    "model-controls": ["uses", "name: Build the checker"],
    "linux-desktop": [
      "uses",
      "name: Install the desktop host's Linux build dependencies",
      "run: node scripts/check-desktop.mjs",
      "name: Upload native desktop smoke failure evidence",
    ],
    "windows-compile": ["uses", "name: Compile every crate and its tests"],
  }
  for (const [id, allowed] of Object.entries(setup)) {
    const { text } = jobBlocks(workflow).find((block) => block.id === id)
    const steps = text.split(/\n {6}- /).slice(1)
    assert.ok(steps.length > allowed.length, id)
    for (const step of steps) {
      if (allowed.some((start) => step.startsWith(start))) continue
      assert.match(
        step,
        /(?:^|\n {8})if: (?:\$\{\{ )?[^\n]*!cancelled\(\)/,
        `${id}: ${step.split("\n")[0]}`,
      )
    }
  }
})

test("the live gateway check runs its test, required, on the programs the run built", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const { text } = jobBlocks(workflow).find((block) => block.id === "live-world")
  assert.match(text, /^ {10}built: eval-programs\r?$/m)
  assert.match(
    text,
    /NESSA_EVAL_LIVE: required\r?\n {8}run: \|\r?\n(?: {10}.*\r?\n)* {10}pnpm eval:test\r?\n/,
  )
})

test("the full aggregate names every other job, and only the unguarded jobs always run", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const blocks = jobBlocks(workflow)
  const aggregate = blocks.find((block) => block.id === "every-check")
  assert.ok(aggregate, "every-check job is missing")
  const needs = neededJobs(aggregate)
  assert.deepEqual(
    needs.toSorted(),
    blocks
      .map((block) => block.id)
      .filter((id) => !AGGREGATES.includes(id))
      .toSorted(),
  )
  assert.match(aggregate.text, /always\(\) && !cancelled\(\)/)
  assert.match(aggregate.text, /node scripts\/ci-result\.mjs/)

  const unguarded = blocks
    .filter((block) => !AGGREGATES.includes(block.id))
    .filter((block) => block.id !== "model-controls")
    .filter((block) => !block.text.includes("needs.changes.outputs.code"))
    .map((block) => block.id)
  assert.deepEqual(unguarded.toSorted(), [...ALWAYS_RUN].toSorted())
})

test("the Windows split preserves full build flags, platform coverage, guards, caches and permissions", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  for (const checkout of [workflow, workflow.replace(/\r?\n/g, "\r\n")]) {
    const blocks = jobBlocks(checkout)
    const local = blocks
      .find((block) => block.id === "local-auth")
      .text.replace(/\r\n/g, "\n")
    const server = blocks.find((block) => block.id === "windows-server-tests").text
    const command =
      /run: node scripts\/rust-packages\.mjs tested node scripts\/cargo-test-parallel\.mjs --concurrency (\d+) --partition (\$\{\{ matrix\.partition \}\}|\S+)(?: --run-packages "(.*)")? -- (.+)\r?$/m
    const localCommand = local.match(command)
    const serverCommand = server.match(command)
    assert.ok(localCommand)
    assert.ok(serverCommand)
    assert.equal(localCommand[1], "2")
    assert.equal(serverCommand[1], "2")
    assert.match(
      server,
      /env:\r?\n(?:[ \t]+#[^\r\n]*\r?\n)*[ \t]+RUST_TEST_THREADS: "2"\r?\n/,
    )
    assert.match(server, /timeout-minutes: 95/)
    assert.match(server, /timeout-minutes: 90/)
    assert.equal(localCommand[2], "${{ matrix.partition }}")
    assert.equal(serverCommand[2], "${{ matrix.partition }}")
    assert.match(server, /partition: \[server-conversation, server-other\]/)
    assert.match(server, /fail-fast: false/)
    assert.match(
      server,
      /name: Windows server library tests \(\$\{\{ matrix\.partition \}\}\)/,
    )
    assert.equal(serverCommand[3], undefined)
    assert.equal(serverCommand[4], "CRATES")
    assert.equal(localCommand[3], undefined)
    assert.equal(localCommand[4], "CRATES")
    assert.ok(
      local.includes(
        "node scripts/rust-packages.mjs tested cargo clippy CRATES --all-targets -- -D warnings",
      ),
    )
    assert.match(local, /fail-fast: false/)
    const matrix = local.match(/matrix:\s+os: \[([^\]]+)\]/)
    assert.ok(matrix)
    const runners = matrix[1].split(",").map((runner) => runner.trim())
    assert.deepEqual(runners, ["windows-latest"])
    assert.match(local, /^ {8}partition: \[remaining\]\r?$/m)
    for (const [id, runner] of [
      ["linux-tests", "ubuntu-22.04"],
      ["macos-tests", "macos-latest"],
    ]) {
      const leg = blocks.find((block) => block.id === id).text
      assert.match(
        leg,
        new RegExp(
          `os: \\[${runner.replace(".", "\\.")}\\]\\r?\\n {8}partition: \\[all\\]`,
        ),
        id,
      )
    }
    assert.match(server, /runs-on: windows-latest/)
    for (const block of [local, server]) {
      assert.match(block, /needs: changes\r?\n/)
      assert.match(
        block,
        block === local
          ? /if: \$\{\{ !cancelled\(\) && needs\.changes\.outputs\.code != 'false' && needs\.changes\.outputs\.windows != 'false' \}\}/
          : /if: \$\{\{ !cancelled\(\) && needs\.changes\.outputs\.code != 'false' && needs\.changes\.outputs\.windows != 'false' \}\}/,
      )
      assert.match(
        block,
        /github\.event_name != 'workflow_dispatch' \|\| github\.event\.inputs\.rust-cache != 'cold'/,
      )
      assert.match(block, /components: clippy,rustfmt/)
      assert.match(block, /node-version: 24/)
      assert.doesNotMatch(block, /permissions:|continue-on-error:|--test-threads|--skip/)
    }
    assert.match(
      local,
      /save-if: \$\{\{ github\.ref == 'refs\/heads\/main' && runner\.os == 'Linux' \}\}/,
    )
    assert.match(server, /shared-key: windows-compile\r?\n\s+save-if: false/)
    assert.match(checkout, /permissions:\r?\n  contents: read\r?\n/)
    assert.match(
      checkout,
      /cancel-in-progress: \$\{\{ github\.event_name == 'pull_request' \}\}/,
    )
    assert.match(
      local,
      /if: \$\{\{ !cancelled\(\) && runner\.os == 'macOS' \}\}\n\s+run: pnpm build\n(?:\s+#.*\n)*\s+- name: [^\n]+\n\s+if: \$\{\{ !cancelled\(\) && runner\.os == 'macOS' \}\}\n\s+run: cargo check -p nessa-app --release --all-targets\n/,
    )
    for (const block of [local, server])
      assert.match(
        block,
        /name: Keep Windows test files on the workspace drive\r?\n\s+if: runner\.os == 'Windows'/,
      )
    assert.match(
      blocks.find((block) => block.id === "gateway-contract").text,
      /node --test scripts\/cargo-test-parallel\/e2e\.test\.mjs scripts\/cargo-test-parallel\/diagnostics\.test\.mjs/,
    )
    assert.doesNotMatch(
      server,
      /--doc|clippy -p|check-desktop|smoke-auth|check-windows-task-scheduler/,
    )
    for (const check of [
      "rust-packages.mjs tested cargo clippy CRATES",
      "node scripts/check-desktop.mjs",
      "check-windows-task-scheduler.ps1",
      "pnpm eval --only AUTHSMOKE-001",
      "pnpm eval --only WINPRIV-001",
    ])
      assert.ok(local.includes(check), check)
  }
})

test("any Windows job failure or unexpected skip fails the aggregate", () => {
  for (const job of ["windows-server-tests", "local-auth"]) {
    for (const result of ["failure", "cancelled", "skipped"]) {
      const evaluated = evaluateChecks(needs("true", { ...compileJobs, [job]: result }))
      assert.equal(evaluated.ok, false)
      assert.equal(evaluated.failures[0].job, job)
    }
  }
})

test("a code change may skip a planned job only on an explicit false", () => {
  for (const [job, output] of Object.entries(PLANNED_SKIPS)) {
    const skipped = { ...compileJobs, [job]: "skipped" }
    assert.equal(evaluateChecks(needs("true", skipped, { [output]: "false" })).ok, true)
    for (const plan of [{}, { [output]: "true" }, { [output]: "" }]) {
      const evaluated = evaluateChecks(needs("true", skipped, plan))
      assert.equal(evaluated.ok, false)
      assert.equal(evaluated.failures[0].job, job)
    }
    const failed = { ...compileJobs, [job]: "failure" }
    assert.equal(evaluateChecks(needs("true", failed, { [output]: "false" })).ok, false)
  }
})

test("a planned skip of one job does not excuse another", () => {
  const evaluated = evaluateChecks(
    needs(
      "true",
      { ...compileJobs, "local-auth": "skipped" },
      { sdk: "false", platform_tests: "false" },
    ),
  )
  assert.equal(evaluated.ok, false)
  assert.equal(evaluated.failures[0].job, "local-auth")
})

test("each planned skip names an output the changes job declares and a job guarded on it", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const blocks = jobBlocks(workflow)
  const changes = blocks.find((block) => block.id === "changes").text
  for (const [job, output] of Object.entries(PLANNED_SKIPS)) {
    assert.match(
      changes,
      new RegExp(
        `^      ${output}: \\$\\{\\{ steps\\.decide\\.outputs\\.${output} \\}\\}`,
        "m",
      ),
    )
    const block = blocks.find((candidate) => candidate.id === job).text
    assert.ok(block.includes(`needs.changes.outputs.${output} != 'false'`), job)
  }
})

test("every answer the plan writes is the output the jobs read", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const changes = jobBlocks(workflow).find((block) => block.id === "changes").text
  const block = changes.match(/\n    outputs:\r?\n((?: {6}\S.*\r?\n)+)/)?.[1] ?? ""
  const declared = Object.fromEntries(
    [...block.matchAll(/^ {6}(\w+): (.+?)\r?$/gm)].map(([, name, value]) => [
      name,
      value,
    ]),
  )
  const written = githubOutput(planChange([], null, { event: "push" }))
    .split("\n")
    .filter(Boolean)
    .map((line) => line.slice(0, line.indexOf("=")))
  assert.deepEqual(
    declared,
    Object.fromEntries(
      written.map((name) => [name, `\${{ steps.decide.outputs.${name} }}`]),
    ),
  )
})

test("a merge queue entry passes with only the long suites and the platform legs skipped", () => {
  const merge = planChange([], null, { event: "merge_group" })
  const outputs = Object.fromEntries(
    githubOutput(merge)
      .trim()
      .split("\n")
      .map((line) => line.split(/=(.*)/s).slice(0, 2)),
  )
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const jobs = jobBlocks(workflow)
    .map((block) => block.id)
    .filter((id) => !AGGREGATES.includes(id) && id !== "changes")
  const skippable = jobs.filter(
    (job) => Object.hasOwn(PLANNED_SKIPS, job) && outputs[PLANNED_SKIPS[job]] === "false",
  )
  assert.deepEqual(skippable.toSorted(), [
    "conversation-checks",
    "evals",
    "linux-desktop",
    "local-auth",
    "macos-rust-tests",
    "sdk-domain-coverage",
    "windows-server-tests",
  ])
  for (let mask = 0; mask < 1 << jobs.length; mask += 1) {
    const results = Object.fromEntries(
      jobs.map((job, index) => [job, mask & (1 << index) ? "skipped" : "success"]),
    )
    const evaluated = evaluateChecks(needs(outputs.code, results, outputs))
    const wrongSkips = jobs.filter(
      (job) => results[job] === "skipped" && !skippable.includes(job),
    )
    assert.equal(evaluated.ok, wrongSkips.length === 0, JSON.stringify(results))
    assert.deepEqual(
      evaluated.failures.map((item) => item.job).toSorted(),
      wrongSkips.toSorted(),
    )
  }
})

test("a merge queue entry lints every crate in the job that always compiles", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  assert.match(workflow, /^ {2}merge_group:\r?$/m)
  const contract = jobBlocks(workflow).find(
    (block) => block.id === "gateway-contract",
  ).text
  assert.ok(!contract.includes("needs.changes.outputs.full"))
  assert.match(
    contract,
    /if: \$\{\{ !cancelled\(\) && github\.event_name == 'merge_group' \}\}\r?\n\s+run: cargo clippy --locked \$\{\{ needs\.changes\.outputs\.rust_packages \}\} --all-targets -- -D warnings/,
  )
})

test("every main push starts at once, and a newer pull request run replaces the older", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  assert.match(
    workflow,
    /^concurrency:\r?\n {2}group: \$\{\{ github\.workflow \}\}-\$\{\{ github\.event_name == 'push' && github\.sha \|\| github\.ref \}\}\r?\n {2}cancel-in-progress: \$\{\{ github\.event_name == 'pull_request' \}\}\r?$/m,
  )
})

test("a main run that a newer main commit replaced plans nothing and still reports green", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  assert.match(
    workflow,
    /plan=\$\(node scripts\/ci-main-run\.mjs\)\r?\n\s+if \[ "\$plan" = superseded \]; then\r?\n\s+: \| EVENT=superseded node scripts\/ci-plan\.mjs --github-output\r?\n\s+exit 0/,
  )
  const plan = planChange([], null, { event: "superseded" })
  const outputs = Object.fromEntries(
    githubOutput(plan)
      .trim()
      .split("\n")
      .map((line) => line.split(/=(.*)/s).slice(0, 2)),
  )
  const skipped = { result: "skipped" }
  const needs = {
    changes: { result: "success", outputs },
    workflows: { result: "success" },
    "state-models": { result: "success" },
    "gateway-contract": skipped,
    frontend: skipped,
    "eval-programs": skipped,
    "live-world": skipped,
    "linux-tests": skipped,
    "macos-tests": skipped,
    "macos-rust-tests": skipped,
    "windows-compile": skipped,
    evals: skipped,
    "local-auth": skipped,
    "conversation-checks": skipped,
    "linux-desktop": skipped,
    "windows-server-tests": skipped,
    "sdk-domain-coverage": skipped,
  }
  assert.equal(outputs.code, "false")
  assert.deepEqual(evaluateChecks(needs), { ok: true, failures: [] })
})

test("a release is tagged only from a main run that compiled the commit", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/tag-release.yml", import.meta.url),
    "utf8",
  )
  assert.match(workflow, /^ {6}actions: read\r?$/m)
  assert.match(
    workflow,
    /select\(\.name == "gateway-contract" and \.conclusion == "success"\)\] \| length'\)"\r?\n\s+if \[ "\$checked" = 0 \]; then[\s\S]*?exit 0\r?\n\s+fi\r?\n\s+version=/,
  )
})

test("only main's half 2 of the macOS Rust tests can run on our own Mac", () => {
  const directory = new URL("../.github/workflows/", import.meta.url)
  const named = readdirSync(directory).flatMap((name) =>
    readFileSync(new URL(name, directory), "utf8")
      .split(/\r?\n/)
      .filter((line) => !/^\s*#/.test(line) && /MAC_RUNNER|self-hosted/.test(line))
      .map((line) => `${name}: ${line.trim()}`),
  )
  assert.deepEqual(named, [
    "local-auth.yml: runs-on: ${{ github.ref == 'refs/heads/main' && matrix.part == 2 && vars.MAC_RUNNER || 'macos-latest' }}",
  ])
})

test("the macOS Rust tests run in halves that together are the whole suite", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const { text } = jobBlocks(workflow).find((block) => block.id === "macos-rust-tests")
  const parts = text.match(/^ {8}part: \[([^\]]+)\]/m)[1].split(",")
  assert.deepEqual(parts.map(Number), [1, 2])
  assert.match(
    text,
    new RegExp(
      `cargo nextest run --profile ci --partition "count:\\$\\{\\{ matrix\\.part \\}\\}/${parts.length}" CRATES`,
    ),
  )
  assert.match(text, /^ {6}fail-fast: false\r?$/m)
  assert.match(
    text,
    /if: \$\{\{ !cancelled\(\) && matrix\.part == 1 \}\}\r?\n {8}run: [^\n]*cargo test --doc CRATES/,
  )
  assert.match(text, /cache-on-failure: false/)
})
