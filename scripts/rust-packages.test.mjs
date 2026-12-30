import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import {
  NOT_SHARED,
  packageArguments,
  packageGroups,
  withPackages,
  workspaceMembers,
  workspacePackages,
} from "./rust-packages.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))
const SCRIPT = join(ROOT, "scripts/rust-packages.mjs")
const read = (path) => readFileSync(join(ROOT, path), "utf8")
const workflows = readdirSync(join(ROOT, ".github/workflows")).filter((name) =>
  /\.ya?ml$/.test(name),
)
const uncommented = (workflow) =>
  read(`.github/workflows/${workflow}`)
    .split(/\r?\n/)
    .filter((line) => !line.trimStart().startsWith("#"))
const calls = (script) =>
  workflows.some((name) =>
    uncommented(name).some((line) => line.includes(`run: node ${script}`)),
  )
const stepsTesting = (workflow, name) =>
  uncommented(workflow).filter((line) =>
    new RegExp(`\\bcargo test\\b.* -p ${name}(?![\\w-])`).test(line),
  )

function workspace(manifest, crates) {
  const root = mkdtempSync(join(tmpdir(), "rust-packages-"))
  writeFileSync(join(root, "Cargo.toml"), manifest)
  for (const [dir, name] of Object.entries(crates)) {
    mkdirSync(join(root, dir), { recursive: true })
    if (name)
      writeFileSync(join(root, dir, "Cargo.toml"), `[package]\nname = "${name}"\n`)
  }
  return root
}

test("the crates read here are the ones Cargo has in its workspace", () => {
  const metadata = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--no-deps", "--offline", "--format-version", "1"],
      {
        cwd: ROOT,
        encoding: "utf8",
        maxBuffer: 1 << 28,
      },
    ),
  )
  assert.deepEqual(
    workspacePackages().sort(),
    metadata.packages.map((each) => each.name).sort(),
  )
})

test("every crate is in the shared steps or left out by name with a reason", () => {
  const packages = workspacePackages()
  const { tested } = packageGroups(packages)
  assert.deepEqual([...tested, ...Object.keys(NOT_SHARED)].sort(), [...packages].sort())
  for (const [name, { why }] of Object.entries(NOT_SHARED))
    assert.match(why, /^[A-Z].{10,}\.$/, name)
})

test("a crate left out is tested where its entry says", () => {
  for (const [name, { tests }] of Object.entries(NOT_SHARED)) {
    if (tests?.startsWith("scripts/")) {
      assert.ok(calls(tests), `no workflow runs ${tests}`)
      assert.match(read(tests), new RegExp(`\\["test", "-p", "${name}"`))
    } else if (tests?.startsWith("node ")) {
      assert.ok(
        workflows.some((each) => uncommented(each).some((line) => line.endsWith(tests))),
      )
    } else if (tests) assert.ok(stepsTesting(tests, name).length > 0, `${tests}: ${name}`)
    else
      for (const workflow of workflows)
        assert.deepEqual(stepsTesting(workflow, name), [], `${workflow}: ${name}`)
  }
})

test("only a program with no tests is left out of every test step", () => {
  const untested = Object.keys(NOT_SHARED).filter((name) => !NOT_SHARED[name].tests)
  assert.deepEqual(untested, ["nessa-terminal-helper"])
  const holdsTests = (dir) =>
    readdirSync(join(ROOT, dir), { withFileTypes: true }).some((entry) =>
      entry.isDirectory()
        ? holdsTests(`${dir}/${entry.name}`)
        : entry.name.endsWith(".rs") &&
          /#\[(\w+::)?test\b/.test(read(`${dir}/${entry.name}`)),
    )
  for (const name of untested) assert.equal(holdsTests(`crates/${name}`), false, name)
})

test("the crates checked once on Linux are linted and tested by the workflow", () => {
  const { linux } = packageGroups(workspacePackages())
  assert.ok(linux.includes("nessa-changes"))
  const workflow = read(".github/workflows/local-auth.yml").replaceAll("\r\n", "\n")
  const steps = workflow.split("\n  local-auth:\n")[1].split(/\n  \w[\w-]*:\n/)[0]
  const guard =
    "      - if: ${{ !cancelled() && needs.changes.outputs.rust != 'false' && runner.os == 'Linux' }}\n"
  const run = "        run: node scripts/rust-packages.mjs linux cargo"
  assert.ok(
    steps.includes(
      `${guard}        env:\n          NESSA_REQUIRE_CONFORMANCE: "1"\n${run} test CRATES\n`,
    ),
  )
  assert.ok(steps.includes(`${guard}${run} clippy CRATES --all-targets -- -D warnings\n`))
})

test("a new crate joins the shared steps and the server's local checks by itself", () => {
  const groups = packageGroups([...workspacePackages(), "nessa-brand-new"])
  assert.ok(groups.tested.includes("nessa-brand-new"))
  assert.ok(groups.server.includes("nessa-brand-new"))
})

test("the three local groups together are the shared steps' crates, each once", () => {
  const { tested, server, auth, sdk } = packageGroups(workspacePackages())
  assert.deepEqual([...server, ...auth, ...sdk].sort(), tested)
})

test("no workflow or package script spells the list out again", () => {
  const files = ["package.json", ...workflows.map((name) => `.github/workflows/${name}`)]
  for (const file of files)
    for (const line of read(file).split("\n"))
      assert.ok((line.match(/-p nessa-/g) ?? []).length < 10, `${file}: ${line}`)
})

test("each local group is checked by its own three package scripts", () => {
  const { scripts } = JSON.parse(read("package.json"))
  for (const group of ["server", "auth", "sdk"]) {
    const run = `node scripts/rust-packages.mjs ${group} cargo`
    assert.equal(scripts[`${group}:fmt:check`], `${run} fmt CRATES -- --check`)
    assert.equal(
      scripts[`${group}:clippy`],
      `${run} clippy CRATES --all-targets -- -D warnings`,
    )
    assert.equal(scripts[`${group}:test`], `${run} test CRATES`)
  }
})

test("a job that checks out only some scripts has every script those import", () => {
  const imports = (path, seen = new Set()) => {
    if (seen.has(path)) return seen
    seen.add(path)
    for (const [, next] of read(path).matchAll(/ from "(\.[^"]+)"/g))
      imports(join(dirname(path), next).replaceAll("\\", "/"), seen)
    return seen
  }
  let checked = 0
  for (const name of workflows) {
    const text = read(`.github/workflows/${name}`).replaceAll("\r\n", "\n")
    for (const [, block] of text.matchAll(/sparse-checkout: \|\n((?: +\/.*\n)+)/g)) {
      const listed = block.trim().split(/\s*\n\s*/)
      for (const entry of listed.filter((path) => /^\/scripts\/.*\.mjs$/.test(path)))
        for (const path of imports(entry.slice(1))) {
          assert.ok(listed.includes(`/${path}`), `${name}: ${entry} needs /${path}`)
          checked += 1
        }
    }
  }
  assert.ok(checked > 0)
})

test("members are read from folders and from a folder's crates", () => {
  const root = workspace(
    '[workspace]\nresolver = "2"\nmembers = ["crates/*", "app/"]\n\n[profile.dev]\n',
    { "crates/b": "b", "crates/a": "a", app: "the-app" },
  )
  writeFileSync(join(root, "crates/notes.txt"), "")
  assert.deepEqual(workspaceMembers(root), ["app", "crates/a", "crates/b"])
  assert.deepEqual(workspacePackages(root), ["the-app", "a", "b"])
})

test("excluded folders are no members", () => {
  const root = workspace(
    '[workspace]\nmembers = ["crates/*"]\nexclude = ["crates/b", "vendor/c"]\n',
    { "crates/b": "b", "crates/a": "a", "vendor/c": "c" },
  )
  assert.deepEqual(workspaceMembers(root), ["crates/a"])
})

test("a workspace this script would read differently from Cargo is refused", () => {
  const refused = (manifest, pattern) =>
    assert.throws(() => workspaceMembers(workspace(manifest, {})), pattern)
  refused('[workspace]\nmembers = ["a"]\nexclude = ["a"]\n', /exclude/)
  refused('[workspace]\nmembers = ["a"]\nexclude = ["b/*"]\n', /exclude/)
  refused('[workspace]\nmembers = ["crates/nessa-*"]\n', /"crates\/nessa-\*"/)
  refused("[package]\n", /no workspace members/)
  refused("[workspace]\nmembers = ['crates/a', \"app\"]\n", /double quotes/)
  refused('[workspace]\nmembers = [ # see [1]\n  "app"]\n', /double quotes/)
  refused("[workspace]\nmembers = []\n", /double quotes/)
  const leftover = workspace('[workspace]\nmembers = ["crates/*"]\n', {
    "crates/a": "a",
    "crates/gone": null,
  })
  assert.throws(() => workspacePackages(leftover), /crates\/gone has no Cargo.toml/)
  assert.throws(() => packageGroups([]), /no crate is left/)
})

test("the gateway's log filter quiets only the crates it names, and their cores", () => {
  const filter = read("crates/nessa-gateway-host/src/core/logging.rs").match(
    /DEFAULT_FILTER: &str = concat!\(([\s\S]*?)\n\);/,
  )[1]
  const levels = [...filter.matchAll(/\b(nessa_[\w:]*)=(\w+)/g)].map((each) =>
    each.slice(1),
  )
  assert.deepEqual(levels[0], ["nessa_", "info"])
  assert.ok(levels.length > 10)
  const quiet = levels.filter(([, level]) => level !== "info").map(([target]) => target)
  for (const name of workspacePackages().map((each) => each.replaceAll("-", "_"))) {
    const nearest = levels
      .map(([target]) => target)
      .filter((target) => name.startsWith(target))
      .sort((a, b) => b.length - a.length)[0]
    assert.ok(
      !quiet.includes(nearest) || [nearest, `${nearest}_core`].includes(name),
      `${nearest} also quiets ${name}: give ${name} a line of its own in logging.rs`,
    )
  }
})

test("the word CRATES becomes the arguments, and must be there once", () => {
  assert.deepEqual(
    withPackages(["cargo", "fmt", "CRATES", "--", "--check"], ["a", "b"]),
    ["cargo", "fmt", "-p", "a", "-p", "b", "--", "--check"],
  )
  assert.throws(() => withPackages(["cargo", "test"], ["a"]), /CRATES once/)
  assert.throws(() => withPackages(["CRATES", "CRATES"], ["a"]), /CRATES once/)
})

test("the command runs with the crates and its exit code is passed on", () => {
  const run = (...args) =>
    spawnSync(process.execPath, [SCRIPT, ...args], { encoding: "utf8" })
  const { auth, tested } = packageGroups(workspacePackages())
  assert.equal(run("tested").stdout, `${packageArguments(tested)}\n`)
  const echo = run(
    "auth",
    "node",
    "-p",
    "process.argv.slice(1).join(' ')",
    "--",
    "CRATES",
  )
  assert.equal(echo.stdout, `${packageArguments(auth)}\n`)
  assert.equal(run("auth", "node", "-e", "process.exit(7)", "--", "CRATES").status, 7)
  if (process.platform !== "win32") {
    const killed = "process.kill(process.pid, 'SIGTERM'); setTimeout(() => {}, 9000)"
    assert.equal(run("auth", "node", "-e", killed, "--", "CRATES").status, 143)
  }
  assert.equal(run("auth", "no-such-program", "CRATES").status, 1)
  assert.equal(run("auth", "node", "-e", "0").status, 1)
  assert.equal(run("everything").status, 1)
  assert.match(run("everything").stderr, /usage: rust-packages\.mjs tested\|/)
})
