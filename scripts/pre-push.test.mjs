import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import {
  chmodSync,
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

import { hooksAction, HOOKS } from "./install-git-hooks.mjs"
import { main, pushedShas, pushVerdict } from "./pre-push.mjs"

const A = "a".repeat(40)
const B = "b".repeat(40)
const ZERO = "0".repeat(40)

test("the pushed commits are the non-deleted local shas git writes", () => {
  const stdin = [
    `refs/heads/topic ${A} refs/heads/topic ${ZERO}`,
    `(delete) ${ZERO} refs/heads/old ${B}`,
    "",
  ].join("\n")
  assert.deepEqual(pushedShas(stdin), [A])
  assert.deepEqual(pushedShas(""), [])
})

test("a push of a clean HEAD runs the checks", () => {
  assert.deepEqual(pushVerdict({ commits: [A, A], head: A, status: "" }), { run: true })
})

test("a push that only deletes refs checks nothing", () => {
  assert.equal(pushVerdict({ commits: [], head: A, status: "" }).run, false)
})

test("a push of a commit that is not HEAD is refused, since the checks read the checkout", () => {
  const verdict = pushVerdict({ commits: [A, B], head: A, status: "" })
  assert.equal(verdict.refuse, true)
  assert.match(verdict.reason, new RegExp(B))
})

test("a checkout with changes the push leaves out is refused, untracked files included", () => {
  for (const status of [" M src/a.ts\n", "?? src/new.ts\n"]) {
    const verdict = pushVerdict({ commits: [A], head: A, status })
    assert.equal(verdict.refuse, true)
    assert.match(verdict.reason, /stash --include-untracked/)
  }
})

/** `main` with git answered from a table, recording what it ran. */
function hook({
  status = "",
  plan,
  checkStatus = 0,
  stdin = `refs/heads/t ${A} refs/heads/t ${ZERO}\n`,
  env = {},
}) {
  const ran = []
  const seen = []
  const lines = []
  const code = main({
    stdin,
    run: (args) => {
      if (args[1] === "--local-env-vars") return "GIT_DIR\nGIT_INDEX_FILE\n"
      if (args[0] === "rev-parse") return `${A}\n`
      if (args[0] === "status") return status
      throw new Error(`unexpected git ${args.join(" ")}`)
    },
    makePlan: (children) => {
      seen.push(children)
      return plan
    },
    runChecks: (commands, children) => {
      seen.push(children)
      ran.push(...commands)
      return checkStatus
    },
    env,
    log: (line) => lines.push(line),
  })
  return { code, ran, lines, seen }
}

test("the hook runs exactly what the plan selects and refuses when one fails", () => {
  const plan = {
    tier: "narrow",
    commands: ["frontend:check", "sdk:check"],
    reason: "narrowed",
  }
  const passed = hook({ plan })
  assert.equal(passed.code, 0)
  assert.deepEqual(passed.ran, plan.commands)
  const failed = hook({ plan, checkStatus: 2 })
  assert.equal(failed.code, 2)
  assert.match(failed.lines.at(-1), /refused: a selected check failed/)
})

test("the checks never see the variables git set for this repository", () => {
  const plan = { tier: "narrow", commands: ["frontend:check"], reason: "narrowed" }
  const result = hook({
    plan,
    env: { PATH: "/bin", GIT_DIR: "/repo/.git/worktrees/w", GIT_INDEX_FILE: "/i" },
  })
  assert.deepEqual(result.seen, [{ PATH: "/bin" }, { PATH: "/bin" }])
})

test("a push of something that is not a commit is refused with a sentence", () => {
  const lines = []
  const code = main({
    stdin: `refs/heads/t ${A} refs/heads/t ${ZERO}\n`,
    run: () => {
      throw new Error("not a commit")
    },
    log: (line) => lines.push(line),
  })
  assert.equal(code, 1)
  assert.match(lines[0], /not a commit/)
})

test("a docs-only plan selects nothing and the push goes on", () => {
  const result = hook({
    plan: { tier: "docs", commands: [], reason: "Markdown" },
  })
  assert.equal(result.code, 0)
  assert.deepEqual(result.ran, [])
})

test("a refused checkout never makes a plan", () => {
  const result = hook({
    status: "?? scratch.txt\n",
    plan: {
      get commands() {
        throw new Error("planned")
      },
    },
  })
  assert.equal(result.code, 1)
  assert.deepEqual(result.ran, [])
})

test("pnpm install turns the hooks on only where nothing else set them", () => {
  assert.deepEqual(hooksAction({ inCheckout: false, hooksPath: null }), { set: false })
  assert.deepEqual(hooksAction({ inCheckout: true, hooksPath: null }), { set: true })
  assert.deepEqual(hooksAction({ inCheckout: true, hooksPath: HOOKS }), { set: false })
  const own = hooksAction({ inCheckout: true, hooksPath: "/home/me/hooks" })
  assert.equal(own.set, false)
  assert.match(own.note, /\/home\/me\/hooks/)
})

test("git push runs the checked-in hook: a failing check or a dirty checkout is refused", (t) => {
  const root = mkdtempSync(join(tmpdir(), "nessa-pre-push-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const work = join(root, "work")
  const remote = join(root, "remote.git")
  const git = (...args) =>
    execFileSync("git", args, { cwd: work, env, stdio: "pipe", encoding: "utf8" })
  const write = (path, text) => {
    const file = join(work, path)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, text)
  }
  // A fixture of its own, whatever repository the suite runs under: a push
  // from a linked worktree runs the suite with GIT_DIR set.
  const local = execFileSync("git", ["rev-parse", "--local-env-vars"], {
    encoding: "utf8",
  })
  const env = { ...process.env }
  for (const name of local.split("\n").filter(Boolean)) delete env[name]
  const here = dirname(fileURLToPath(import.meta.url))
  mkdirSync(work)
  execFileSync("git", ["init", "--bare", "--initial-branch=main", remote], {
    stdio: "pipe",
  })
  git("init", "--initial-branch=main")
  git("config", "user.name", "Pre-push fixture")
  git("config", "user.email", "pre-push@localhost")
  for (const name of [
    "pre-push.mjs",
    "pre-push-reaper.py",
    "check-changed.mjs",
    "check-frontend-inputs.mjs",
    "documentation-only.mjs",
    "product-protocol/outputs.mjs",
  ]) {
    mkdirSync(dirname(join(work, "scripts", name)), { recursive: true })
    copyFileSync(join(here, name), join(work, "scripts", name))
  }
  mkdirSync(join(work, HOOKS))
  copyFileSync(join(here, "..", HOOKS, "pre-push"), join(work, HOOKS, "pre-push"))
  chmodSync(join(work, HOOKS, "pre-push"), 0o755)
  // One check in the chain, which fails while `fail` exists.
  const scripts = {
    check: "pnpm frontend:check",
    "frontend:changed":
      "node -e \"process.exit(require('fs').existsSync('src/fail') ? 3 : process.env.GIT_DIR ? 4 : 0)\"",
    "scripts:push:test": 'node -e ""',
    test: "pnpm test:github-webhooks",
    "test:github-webhooks":
      "node -e \"process.exit(require('fs').existsSync('packages/github-webhooks/fail') ? 7 : 0)\"",
    "verify:desktop:test": 'node -e ""',
    typecheck: 'node -e ""',
  }
  write("package.json", JSON.stringify({ scripts }))
  write("src/a.ts", "export {}\n")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-m", "base")
  git("remote", "add", "origin", remote)
  git("push", "--no-verify", "origin", "main")
  git("fetch", "origin")
  git("config", "core.hooksPath", HOOKS)
  git("checkout", "-b", "topic")
  const push = (from = work, branch = "topic") =>
    spawnSync("git", ["push", "origin", branch], { cwd: from, env, encoding: "utf8" })

  write("README.md", "docs\n")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-m", "docs")
  const docs = push()
  assert.equal(docs.status, 0, docs.stderr)
  assert.doesNotMatch(docs.stderr, /running pnpm/)

  write("src/a.ts", "export const a = 1\n")
  write("src/fail", "")
  git("add", "src")
  git("-c", "commit.gpgsign=false", "commit", "-m", "failing check")
  const failing = push()
  assert.notEqual(failing.status, 0)
  assert.match(
    failing.stderr,
    /running pnpm frontend:changed, pnpm verify:desktop:test, pnpm typecheck/,
  )
  assert.match(failing.stderr, /refused: a selected check failed/)

  git("rm", "-q", "src/fail")
  write("scratch.txt", "left out\n")
  git("-c", "commit.gpgsign=false", "commit", "-m", "fixed")
  const dirty = push()
  assert.notEqual(dirty.status, 0)
  assert.match(dirty.stderr, /\?\? scratch\.txt/)

  rmSync(join(work, "scratch.txt"))
  const clean = push()
  assert.equal(clean.status, 0, clean.stderr)
  assert.match(
    clean.stderr,
    /running pnpm frontend:changed, pnpm verify:desktop:test, pnpm typecheck/,
  )

  // From a linked worktree git runs the hook with GIT_DIR set; the check
  // above exits 4 if it reaches it.
  const tree = join(root, "tree")
  git("worktree", "add", "-q", "-b", "side", tree)
  writeFileSync(join(tree, "src", "a.ts"), "export const a = 2\n")
  execFileSync("git", ["-c", "commit.gpgsign=false", "commit", "-qam", "side"], {
    cwd: tree,
    env,
  })
  const linked = push(tree, "side")
  assert.equal(linked.status, 0, linked.stderr)
  assert.match(
    linked.stderr,
    /running pnpm frontend:changed, pnpm verify:desktop:test, pnpm typecheck/,
  )

  git("checkout", "-b", "wrapper", "main")
  write(
    "package.json",
    JSON.stringify({
      scripts: { ...scripts, "test:github-webhooks": 'node -e "process.exit(7)"' },
    }),
  )
  git("-c", "commit.gpgsign=false", "commit", "-qam", "failing wrapper")
  const wrapper = push(work, "wrapper")
  assert.notEqual(wrapper.status, 0)
  assert.match(wrapper.stderr, /narrow plan/)
  assert.match(
    wrapper.stderr,
    /running pnpm frontend:changed, pnpm scripts:push:test, pnpm test:github-webhooks/,
  )
  assert.match(wrapper.stderr, /refused: a selected check failed/)
  assert.equal(git("ls-remote", "origin", "refs/heads/wrapper"), "")

  git("checkout", "-b", "webhook", "main")
  write("package.json", JSON.stringify({ scripts: { ...scripts, test: 'node -e ""' } }))
  write("packages/github-webhooks/fail", "")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-m", "root test drops webhook coverage")
  const webhook = push(work, "webhook")
  assert.notEqual(webhook.status, 0)
  assert.match(webhook.stderr, /full plan/)
  assert.match(
    webhook.stderr,
    /running pnpm scripts:push:test, pnpm test:github-webhooks, pnpm check/,
  )
  assert.match(webhook.stderr, /refused: a selected check failed/)
  assert.equal(git("ls-remote", "origin", "refs/heads/webhook"), "")
})
