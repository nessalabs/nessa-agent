import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { Readable } from "node:stream"
import test from "node:test"

import {
  appendGithubOutput,
  changedPaths,
  gitBase,
  gitOutput,
  pnpmInvocation,
  quoteWinArg,
  readStdin,
  runScripts,
} from "./diff-plan-support.mjs"

test("gitOutput runs git in the requested cwd and returns null on failure", (t) => {
  const root = mkdtempSync(join(tmpdir(), "diff-plan-support-git-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  execFileSync("git", ["init", "-q", "-b", "main"], { cwd: root })
  assert.equal(
    gitOutput(["rev-parse", "--is-inside-work-tree"], { cwd: root })?.trim(),
    "true",
  )
  assert.equal(
    gitOutput(["rev-parse", "--verify", "refs/heads/missing"], { cwd: root }),
    null,
  )
})

test("gitBase picks the nearest merge base of main and build branches", () => {
  const ownCommits = { "main-fork": 9, "old-build": 7, "build-fork": 2 }
  const git = (forks, head) => (args) => {
    if (args[0] === "symbolic-ref") return head === undefined ? null : `${head}\n`
    if (args[0] === "for-each-ref")
      return Object.keys(forks)
        .filter((branch) => branch.includes("/build/"))
        .join("\n")
    if (args[0] === "rev-list") return `${ownCommits[args[2].split("..")[0]]}\n`
    return Object.hasOwn(forks, args[2]) ? `${forks[args[2]]}\n` : null
  }
  const wave = "refs/remotes/origin/build/wave"
  const old = "refs/remotes/origin/build/old"
  const main = { "origin/main": "main-fork" }
  assert.equal(gitBase(git(main)), "main-fork")
  assert.equal(
    gitBase(git({ ...main, [wave]: "build-fork", [old]: "old-build" })),
    "build-fork",
  )
  assert.equal(
    gitBase(git({ ...main, [wave]: "build-fork" }, "refs/heads/build/wave")),
    "main-fork",
  )
  assert.equal(gitBase(git({})), null)
})

test("changedPaths merges diff and untracked paths and fails closed without a base", () => {
  const git = (args) => {
    if (args[0] === "merge-base" && args[2] === "origin/main") return "abc\n"
    if (args[0] === "diff") return "src/a.ts\0src/b.ts\0"
    if (args[0] === "ls-files") return "src/b.ts\0src/with space.ts\0"
    return null
  }
  assert.deepEqual(changedPaths(git), ["src/a.ts", "src/b.ts", "src/with space.ts"])
  assert.deepEqual(
    changedPaths(() => null),
    [],
  )
})

test("quoteWinArg leaves safe tokens bare and quotes whitespace or quotes", () => {
  assert.equal(quoteWinArg("frontend:check"), "frontend:check")
  assert.equal(quoteWinArg("src/a b.ts"), '"src/a b.ts"')
  assert.equal(quoteWinArg('say "hi"'), '"say \\"hi\\""')
})

test("pnpmInvocation supports single script tokens and argument arrays across platforms", () => {
  const unixSingle = pnpmInvocation("frontend:check", "linux")
  assert.deepEqual(unixSingle, {
    file: "pnpm",
    args: ["frontend:check"],
    options: { stdio: "inherit" },
  })

  const winSingle = pnpmInvocation("frontend:check", "win32")
  assert.match(winSingle.file, /cmd(\.exe)?$/i)
  assert.deepEqual(winSingle.args, ["/d", "/s", "/c", '"pnpm frontend:check"'])
  assert.deepEqual(winSingle.options, {
    stdio: "inherit",
    windowsVerbatimArguments: true,
  })

  const winArray = pnpmInvocation(["exec", "vitest", "related", "src/a b.ts"], "win32", {
    cwd: "/repo",
  })
  assert.deepEqual(winArray.args, [
    "/d",
    "/s",
    "/c",
    '"pnpm exec vitest related "src/a b.ts""',
  ])
  assert.deepEqual(winArray.options, {
    cwd: "/repo",
    stdio: "inherit",
    windowsVerbatimArguments: true,
  })

  assert.throws(() => pnpmInvocation("check && calc", "linux"), /not one token/)
  assert.throws(() => pnpmInvocation("check|more", "win32"), /not one token/)
})

test("runScripts stops on first non-zero status and propagates spawn errors", () => {
  const calls = []
  const status = runScripts(
    ["a:check", "b:check"],
    (file, args) => {
      calls.push([file, args])
      return { status: 3 }
    },
    "linux",
  )
  assert.equal(status, 3)
  assert.deepEqual(calls, [["pnpm", ["a:check"]]])

  const error = Object.assign(new Error("ENOENT"), { code: "ENOENT" })
  assert.throws(
    () => runScripts(["a:check"], () => ({ error, status: null }), "linux"),
    /ENOENT/,
  )
})

test("readStdin collects all chunks from an async iterable stream", async () => {
  const stream = Readable.from(["src/a.ts\n", "src/b.ts\n"])
  assert.equal(await readStdin(stream), "src/a.ts\nsrc/b.ts\n")
})

test("appendGithubOutput appends strings or line arrays and rejects unset output paths", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "diff-plan-support-out-"))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const target = join(dir, "github-output.txt")
  writeFileSync(target, "")

  appendGithubOutput(["mode=related", "run_client=false"], target)
  appendGithubOutput("run_webhooks=true\n", target)
  appendGithubOutput([], target)
  assert.equal(
    readFileSync(target, "utf8"),
    "mode=related\nrun_client=false\nrun_webhooks=true\n",
  )

  assert.throws(() => appendGithubOutput(["a=1"], ""), /GITHUB_OUTPUT is not set/)
})
