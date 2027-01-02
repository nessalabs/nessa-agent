import assert from "node:assert/strict"
import { globSync, readFileSync } from "node:fs"
import test from "node:test"
import { fileURLToPath } from "node:url"

const SAVES = {
  ".github/actions/eval-programs/action.yml": ["eval-programs"],
  ".github/workflows/local-auth.yml": [
    "windows-compile",
    "linux-desktop",
    "local-auth",
    "macos-rust-tests",
    "sdk-domain-coverage",
  ],
}

const root = fileURLToPath(new URL("../", import.meta.url))
const read = (path) => readFileSync(`${root}${path}`, "utf8").replace(/\r\n/g, "\n")
const files = globSync(".github/{workflows,actions/*}/*.yml", { cwd: root })
  .map((path) => path.replaceAll("\\", "/"))
  .toSorted()

function cacheSteps(path) {
  const steps = []
  let job
  for (const part of read(path).split(/\n(?= {2}[a-z][\w-]*:\n| +- )/)) {
    job = part.match(/^ {2}([a-z][\w-]*):\n/)?.[1] ?? job
    if (/uses: Swatinem\/rust-cache@/.test(part)) steps.push({ job, text: part })
  }
  return steps
}

test("only the listed jobs save a Rust cache, so together they fit GitHub's 10 GB", () => {
  let steps = 0
  for (const path of files) {
    const found = cacheSteps(path)
    steps += found.length
    const saving = found.filter(({ text }) => !/^ +save-if: false$/m.test(text))
    for (const { text } of saving)
      assert.match(text, /^ +save-if: \$\{\{ github\.ref == 'refs\/heads\/main'/m, path)
    assert.deepEqual(
      saving.map(({ job, text }) => text.match(/^ +shared-key: ([a-z-]+)$/m)?.[1] ?? job),
      Object.hasOwn(SAVES, path) ? SAVES[path] : [],
      path,
    )
  }
  const uses = files.flatMap((path) => read(path).match(/uses: Swatinem\/rust-cache@/g))
  assert.equal(steps, uses.filter(Boolean).length)
})

test("a job that saves no Rust cache reads one that another job saves", () => {
  const saved = Object.values(SAVES).flat()
  for (const path of files)
    for (const { text } of cacheSteps(path)) {
      if (!/^ +save-if: false$/m.test(text)) continue
      if (path.endsWith("stage-runtime-phases.yml")) continue
      assert.ok(saved.includes(text.match(/^ +shared-key: ([a-z-]+)$/m)?.[1]), path)
    }
  assert.match(
    read(".github/workflows/local-auth.yml"),
    /shared-key: \$\{\{ runner\.os == 'macOS' && 'macos-rust-tests' \|\| runner\.os == 'Windows' && 'windows-compile' \|\| '' \}\}/,
  )
})

test("only a finished eval-programs build saves their cache", () => {
  const programs = read(".github/actions/eval-programs/action.yml")
  assert.match(programs, /^ {8}cache-on-failure: false$/m)
  assert.ok(
    programs.indexOf("Swatinem/rust-cache@") <
      programs.indexOf("uses: ./.github/actions/eval-world"),
  )
  assert.match(programs, /^ {8}rust-cache: cold$/m)
})

test("whether a cache is saved never depends on an action's input", () => {
  for (const path of files)
    for (const { text } of cacheSteps(path))
      assert.doesNotMatch(text.match(/^ +save-if: .*$/m)[0], /inputs\./, path)
})
