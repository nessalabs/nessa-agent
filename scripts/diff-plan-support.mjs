import { spawnSync } from "node:child_process"
import { appendFileSync } from "node:fs"

const BUILD_BRANCHES = "refs/remotes/origin/build"
export const PNPM_SCRIPT_TOKEN = /^[A-Za-z0-9:_-]+$/

export function gitOutput(args, { cwd } = {}) {
  const options = cwd === undefined ? { encoding: "utf8" } : { cwd, encoding: "utf8" }
  const result = spawnSync("git", args, options)
  if (result.status !== 0) return null
  return result.stdout
}

export function gitBase(git = gitOutput) {
  const mergeBase = (branch) => git(["merge-base", "HEAD", branch])?.trim() || null
  const onBuildBranch = git(["symbolic-ref", "HEAD"])?.startsWith("refs/heads/build/")
  const builds = onBuildBranch
    ? ""
    : (git(["for-each-ref", "--format=%(refname)", BUILD_BRANCHES]) ?? "")
  const own = (base) => Number(git(["rev-list", "--count", `${base}..HEAD`]) ?? Infinity)
  const bases = [
    mergeBase("origin/main") ?? mergeBase("main"),
    ...builds.split("\n").filter(Boolean).map(mergeBase),
  ].filter((base) => base !== null)
  return bases.reduce(
    (nearest, base) => (nearest !== null && own(nearest) <= own(base) ? nearest : base),
    null,
  )
}

export function changedPaths(git = gitOutput, base = gitBase(git)) {
  if (!base) return []
  const diff = git(["diff", "--name-only", "--no-renames", "-z", base])
  const untracked = git(["ls-files", "--others", "--exclude-standard", "-z"])
  if (diff === null || untracked === null) return []
  return [...new Set([...diff.split("\0"), ...untracked.split("\0")].filter(Boolean))]
}

export function quoteWinArg(arg) {
  if (/^[A-Za-z0-9._/:@+-]+$/.test(arg)) return arg
  return `"${arg.replace(/"/g, '\\"')}"`
}

export function pnpmInvocation(args, platform = process.platform, { cwd } = {}) {
  let tokens
  if (typeof args === "string") {
    if (!PNPM_SCRIPT_TOKEN.test(args)) {
      throw new Error(`pnpm script name is not one token: ${args}`)
    }
    tokens = [args]
  } else if (Array.isArray(args)) {
    tokens = args
  } else {
    throw new Error("pnpmInvocation expects a script name or argument array")
  }
  if (platform === "win32") {
    const commandLine = ["pnpm", ...tokens.map(quoteWinArg)].join(" ")
    const options =
      cwd === undefined
        ? { stdio: "inherit", windowsVerbatimArguments: true }
        : { cwd, stdio: "inherit", windowsVerbatimArguments: true }
    return {
      file: process.env.comspec || process.env.ComSpec || "cmd.exe",
      args: ["/d", "/s", "/c", `"${commandLine}"`],
      options,
    }
  }
  const options = cwd === undefined ? { stdio: "inherit" } : { cwd, stdio: "inherit" }
  return { file: "pnpm", args: tokens, options }
}

export function runScripts(commands, spawn = spawnSync, platform = process.platform) {
  for (const command of commands) {
    const launch = pnpmInvocation(command, platform)
    const result = spawn(launch.file, launch.args, launch.options)
    if (result.error) throw result.error
    if ((result.status ?? 1) !== 0) return result.status ?? 1
  }
  return 0
}

export async function readStdin(stream = process.stdin) {
  let text = ""
  if (typeof stream.setEncoding === "function") stream.setEncoding("utf8")
  for await (const chunk of stream) text += chunk
  return text
}

export function appendGithubOutput(lines, outputPath = process.env.GITHUB_OUTPUT) {
  if (!outputPath) throw new Error("GITHUB_OUTPUT is not set")
  const text = Array.isArray(lines)
    ? lines.length === 0
      ? ""
      : `${lines.join("\n")}\n`
    : lines
  appendFileSync(outputPath, text)
}

export function discoverChangedFiles(root, requestedBase = null) {
  const git = (args) => gitOutput(args, { cwd: root })
  const base = requestedBase ?? gitBase(git)
  if (base === null)
    throw new Error("no merge base with main or a build branch; pass --base <ref>")
  const diffBase = requestedBase
    ? git(["merge-base", "HEAD", requestedBase])?.trim() || requestedBase
    : base
  const strictGit = (args) => {
    const out = git(args)
    if (out === null) throw new Error(`git ${args.join(" ")} failed`)
    return out
  }
  return { base, files: changedPaths(strictGit, diffBase).sort() }
}

export function resolveCommand(cmd, args, root, platform = process.platform) {
  if (cmd === "pnpm") return pnpmInvocation(args, platform, { cwd: root })
  return { file: cmd, args, options: { cwd: root, stdio: "inherit" } }
}
