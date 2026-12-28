#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath, pathToFileURL } from "node:url"

import { runScripts } from "./diff-plan-support.mjs"

const DELETED = /^0+$/

export function pushedShas(text) {
  return text
    .split("\n")
    .map((line) => line.trim().split(/\s+/))
    .filter((fields) => fields.length === 4 && !DELETED.test(fields[1]))
    .map((fields) => fields[1])
}

export function pushVerdict({ commits, head, status }) {
  if (commits.length === 0) return { run: false, reason: "the push only deletes refs" }
  const others = commits.filter((commit) => commit !== head)
  if (others.length > 0) {
    return {
      refuse: true,
      reason:
        `the push sends ${others.join(", ")}, which is not HEAD (${head}), and the checks ` +
        "read the checkout. Check out what you push, or push HEAD.",
    }
  }
  const changed = status.split("\n").filter((line) => line.trim().length > 0)
  if (changed.length > 0) {
    return {
      refuse: true,
      reason:
        "the checkout has changes the push leaves out, and the checks would read them:\n" +
        changed.map((line) => `  ${line}`).join("\n") +
        "\nCommit them, or put them aside with `git stash --include-untracked`.",
    }
  }
  return { run: true }
}

function git(args) {
  const result = spawnSync("git", args, { encoding: "utf8" })
  if (result.error) throw result.error
  if (result.status !== 0)
    throw new Error(`git ${args.join(" ")} failed: ${result.stderr.trim()}`)
  return result.stdout
}

export function checkEnvironment(env, localVariables) {
  const clean = { ...env }
  for (const name of localVariables) delete clean[name]
  return clean
}

function changedPlan(env) {
  const script = fileURLToPath(new URL("./push-plan.mjs", import.meta.url))
  const result = spawnSync(process.execPath, [script], {
    encoding: "utf8",
    env,
    stdio: ["ignore", "pipe", "inherit"],
  })
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error("push-plan.mjs failed")
  return JSON.parse(result.stdout)
}

export function main({
  stdin = readFileSync(0, "utf8"),
  run = git,
  makePlan = changedPlan,
  runChecks = (commands, env) =>
    runScripts(commands, (file, args, options) => {
      const started = Date.now()
      const result = spawnSync(file, args, { ...options, env })
      const seconds = ((Date.now() - started) / 1000).toFixed(1)
      process.stderr.write(`pre-push: ${args.at(-1)} took ${seconds} s\n`)
      return result
    }),
  env = process.env,
  log = (line) => process.stderr.write(`${line}\n`),
} = {}) {
  let commits
  try {
    commits = pushedShas(stdin).map((sha) =>
      run(["rev-parse", "--verify", `${sha}^{commit}`]).trim(),
    )
  } catch {
    log(
      "pre-push: refused: the push sends an object that is not a commit or a tag of one",
    )
    log("pre-push: `git push --no-verify` skips this hook.")
    return 1
  }
  const verdict = pushVerdict({
    commits,
    head: commits.length > 0 ? run(["rev-parse", "HEAD"]).trim() : "",
    status:
      commits.length > 0 ? run(["status", "--porcelain", "--untracked-files=all"]) : "",
  })
  if (verdict.refuse) {
    log(`pre-push: refused: ${verdict.reason}`)
    log("pre-push: `git push --no-verify` skips this hook.")
    return 1
  }
  if (!verdict.run) {
    log(`pre-push: nothing to check: ${verdict.reason}`)
    return 0
  }
  const children = checkEnvironment(
    env,
    run(["rev-parse", "--local-env-vars"]).split("\n").filter(Boolean),
  )
  const plan = makePlan(children)
  log(`pre-push: ${plan.tier} plan: ${plan.reason}`)
  if (plan.commands.length === 0) return 0
  log(`pre-push: running ${plan.commands.map((command) => `pnpm ${command}`).join(", ")}`)
  const status = runChecks(plan.commands, children)
  if (status !== 0) log("pre-push: refused: a selected check failed")
  return status
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) process.exitCode = main()
