#!/usr/bin/env node
import { appendFileSync, readFileSync, readdirSync, statSync } from "node:fs"
import { join, relative, sep } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { documentationOnly, inertPath } from "./documentation-only.mjs"
import {
  packageArguments,
  packageGroups,
  workspaceMembers,
  workspacePackages,
} from "./rust-packages.mjs"

export const RUST_TEST_PACKAGES = packageGroups(workspacePackages()).tested

export const FILES_API_LIMIT = 3000

export const STRESS_SHARDS = 4

const PACKAGING =
  /^(scripts\/desktop\/(prepare|materialize-bin-links|precompress-web|runtime-|release-|build|bundle-|host-bundle|host-runtime|panel-bundle|messages-bundle|elf-|verify-)|scripts\/terminal\/|src-tauri\/(tauri[^/]*\.json|build\.rs|Cargo\.toml)$|crates\/nessa-sdk\/harnesses\/|\.github\/workflows\/(local-auth|release|host-bundle)\.yml$)/

export const WINDOWS_SCHEDULE = "17 6 * * *"

export const STRESS_EVENTS = ["schedule", "workflow_dispatch"]

export function stressShards(count) {
  return Array.from({ length: count }, (_, n) => `${n + 1}/${count}`)
}

const FRONTEND_ROOTS = ["src/", "packages/", "verification/", "docs/", "experiments/"]
const ROOT_FRONTEND_FILE =
  /^[^/]+\.(html|ts|tsx|js|mjs|cjs|json|ya?ml|css)$|^nessa-ui-revision$|^\.prettierignore$/
const PLATFORM_PATH =
  /(^|[/_.-])(windows|win32|macos|darwin|linux|unix|platform)([/_.-]|$)/i
const PLATFORM_WORDS =
  "unix|windows|target_os|target_family|target_env|target_arch|target_vendor"
const SYSTEM_CRATES = "libc|nix|windows_sys|windows|objc2\\w*|core_foundation\\w*|cocoa"
export const PLATFORM_CODE = new RegExp(
  `\\bcfg(?:_attr)?!?\\s*\\([^\\]]{0,400}?\\b(?:${PLATFORM_WORDS})\\b|\\bstd::os::|\\b(?:${SYSTEM_CRATES})::|CARGO_CFG_(?:TARGET|UNIX|WINDOWS)`,
)
const PLATFORM_LINE = new RegExp(
  `cfg!?\\s*\\(|(?:${PLATFORM_WORDS}|macos)\\b|std::os::|(?:${SYSTEM_CRATES})::`,
  "i",
)
const PLATFORM_MODULE = new RegExp(
  `#\\[cfg(?:_attr)?\\s*\\([^\\]]*?\\b(?:${PLATFORM_WORDS})\\b[^\\]]*\\]\\s*((?:(?:#\\[[^\\]]*\\]|//[^\\n]*\\n)\\s*)*)(?:pub(?:\\([^)]*\\))?\\s+)?mod\\s+(\\w+)`,
  "g",
)

export function memberManifest(manifest) {
  const pkg = manifest.match(/^\[package\][\s\S]*?^\s*name\s*=\s*"([^"]+)"/m)
  if (!pkg) throw new Error("a member Cargo.toml has no package name")
  const paths = [...manifest.matchAll(/\bpath\s*=\s*"([^"]+)"/g)].map((item) => item[1])
  return { name: pkg[1], paths }
}

function normalise(path) {
  const parts = []
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue
    if (part === "..") parts.pop()
    else parts.push(part)
  }
  return parts.join("/")
}

export function workspaceGraph(members) {
  const byDir = new Map()
  for (const member of members) {
    const { name, paths } = memberManifest(member.manifest)
    byDir.set(member.dir, {
      name,
      dir: member.dir,
      paths,
      text: member.text,
      platformText: member.platformText ?? "",
      platformFiles: [...(member.platformFiles ?? [])],
    })
  }
  const dependents = new Map(
    [...byDir.values()].map((member) => [member.name, new Set()]),
  )
  for (const member of byDir.values()) {
    for (const path of member.paths) {
      const target = byDir.get(normalise(`${member.dir}/${path}`))
      if (target) dependents.get(target.name).add(member.name)
    }
  }
  for (const reader of byDir.values())
    for (const read of byDir.values()) {
      const folder = read.dir.split("/").at(-1)
      if (reader !== read && reader.text.includes(`../${folder}/src`))
        dependents.get(read.name).add(reader.name)
    }
  return { members: [...byDir.values()], dependents }
}

export function memberOf(graph, path) {
  return graph.members.find((member) => path.startsWith(`${member.dir}/`))
}

export function reachableDependents(startNames, graph) {
  const reached = new Set(startNames)
  const queue = [...reached]
  while (queue.length > 0) {
    const name = queue.pop()
    for (const dependent of graph.dependents.get(name) ?? []) {
      if (reached.has(dependent)) continue
      reached.add(dependent)
      queue.push(dependent)
    }
  }
  return [...reached]
}

function frontendPath(path) {
  return (
    FRONTEND_ROOTS.some((root) => path.startsWith(root)) || ROOT_FRONTEND_FILE.test(path)
  )
}

function mentions(text, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
  return new RegExp(
    `(^|[^A-Za-z0-9_.-])${escaped}(?![A-Za-z0-9_/-]|\\.[A-Za-z0-9])`,
  ).test(text)
}

function namesFor(path) {
  const parts = path.split("/")
  const names = [path, parts.at(-1)]
  for (let end = 2; end < parts.length; end += 1)
    names.push(parts.slice(0, end).join("/"))
  return [...new Set(names)]
}

function platformPath(member, path) {
  return (
    PLATFORM_PATH.test(path.slice(member.dir.length)) ||
    member.platformFiles.some((platform) =>
      platform.endsWith("/") ? path.startsWith(platform) : path === platform,
    )
  )
}

function platformReason(member, path, file) {
  const inside = path.slice(member.dir.length)
  if (PLATFORM_PATH.test(inside)) return "names a platform"
  if (!path.endsWith(".rs"))
    return member.platformText.includes(path.split("/").at(-1))
      ? "is named by platform code"
      : null
  if (typeof file.patch !== "string") return "no diff to read"
  if (platformPath(member, path)) return "is platform code"
  if (changedLines(file.patch).some((line) => PLATFORM_LINE.test(line)))
    return "changes platform-specific code"
  return null
}

function changedLines(patch) {
  return patch
    .split("\n")
    .filter((line) => /^[+-]/.test(line) && !/^(\+\+\+|---) /.test(line))
}

function planScope(files, graph, event) {
  const everything = (reason) => ({
    code: true,
    rust: true,
    rustPackages: [...RUST_TEST_PACKAGES],
    sdk: true,
    platformTests: true,
    full: true,
    packaging: event !== "push",
    reasons: [reason],
  })
  const paths = files.flatMap((file) =>
    [file.filename, file.previous_filename].filter((path) => typeof path === "string"),
  )
  if (event === "merge_group")
    return {
      code: true,
      rust: true,
      rustPackages: [...RUST_TEST_PACKAGES],
      sdk: false,
      platformTests: false,
      full: false,
      packaging: false,
      reasons: ["merge_group runs the checks a merge waits for on the newest main"],
    }
  if (event === "superseded")
    return {
      code: false,
      rust: false,
      rustPackages: [],
      sdk: false,
      platformTests: false,
      full: false,
      packaging: false,
      reasons: ["a newer commit on the branch has a run that checks this one too"],
    }
  if (event !== "pull_request") return everything(`${event} runs everything`)
  if (files.length === 0) return everything("no changed files were reported")
  if (files.length >= FILES_API_LIMIT) return everything("the file list may be cut")
  if (documentationOnly(paths))
    return {
      code: false,
      rust: false,
      rustPackages: [],
      sdk: false,
      platformTests: false,
      full: true,
      packaging: false,
      reasons: ["documentation only"],
    }

  const reached = new Set()
  const reasons = []
  let platformTests = false
  for (const file of files) {
    for (const path of [file.filename, file.previous_filename]) {
      if (typeof path !== "string" || path.trim() === "" || inertPath(path)) continue
      const member = memberOf(graph, path)
      if (member && path !== `${member.dir}/Cargo.toml`) {
        reached.add(member.name)
        reasons.push(`${path}: in ${member.name}`)
        const fromOutside = `../${path.slice(path.indexOf(member.dir.split("/").at(-1)))}`
        for (const reader of graph.members)
          if (reader !== member && reader.text.includes(fromOutside)) {
            reached.add(reader.name)
            reasons.push(`${path}: read by ${reader.name}`)
          }
        const platform = platformReason(member, path, file)
        if (platform) {
          platformTests = true
          reasons.push(`${path}: ${platform}`)
        }
        continue
      }
      if (!member && (frontendPath(path) || path.endsWith(".md"))) {
        const names = namesFor(path)
        for (const candidate of graph.members) {
          if (names.some((name) => mentions(candidate.text, name))) {
            if (names.some((name) => mentions(candidate.platformText, name))) {
              platformTests = true
              reasons.push(`${path}: named by platform code in ${candidate.name}`)
            }
            reached.add(candidate.name)
            reasons.push(`${path}: named by ${candidate.name}`)
          }
        }
        continue
      }
      const all = everything(`${path}: reaches every crate`)
      return { ...all, reasons: [...reasons, ...all.reasons] }
    }
  }

  const allReached = new Set(reachableDependents(reached, graph))
  const rustPackages = RUST_TEST_PACKAGES.filter((name) => allReached.has(name))
  const rust = rustPackages.length > 0
  return {
    code: true,
    rust,
    rustPackages,
    reached: [...allReached].sort(),
    sdk: allReached.has("nessa-sdk"),
    platformTests: rust && platformTests,
    full: true,
    packaging: paths.some((path) => PACKAGING.test(path)),
    reasons,
  }
}

export function planChange(files, graph, { event = "pull_request", schedule = "" } = {}) {
  const scope = planScope(files, graph, event)
  return {
    ...scope,
    windows:
      event === "workflow_dispatch" ||
      (event === "schedule" && schedule === WINDOWS_SCHEDULE),
    stressShards:
      scope.code && STRESS_EVENTS.includes(event) ? stressShards(STRESS_SHARDS) : [],
  }
}

export function githubOutput(plan) {
  return [
    `code=${plan.code}`,
    `rust=${plan.rust}`,
    `rust_packages=${packageArguments(plan.rustPackages)}`,
    `sdk=${plan.sdk}`,
    `platform_tests=${plan.platformTests}`,
    `full=${plan.full}`,
    `windows=${plan.windows}`,
    `packaging=${plan.packaging}`,
    `stress=${plan.stressShards.length > 0}`,
    `stress_shards=${JSON.stringify(plan.stressShards.length > 0 ? plan.stressShards : ["none"])}`,
    "",
  ].join("\n")
}

export function stringLiterals(source) {
  const withoutComments = source.replace(/^\s*\/\/.*$/gm, "")
  return [...withoutComments.matchAll(/"(?:[^"\\\n]|\\.)*"/g)].map((match) => match[0])
}

export function platformModuleFiles(file, source) {
  const folder = file.slice(0, file.lastIndexOf("/") + 1)
  const stem = file.slice(folder.length).replace(/\.rs$/, "")
  const homes = ["mod", "lib", "main"].includes(stem)
    ? [folder]
    : [folder, `${folder}${stem}/`]
  const files = []
  for (const match of source.matchAll(PLATFORM_MODULE)) {
    const path = match[1].match(/#\[path\s*=\s*"([^"]+)"/)
    const targets = path
      ? [normalise(`${folder}${path[1]}`)]
      : homes.map((home) => `${home}${match[2]}.rs`)
    for (const target of targets)
      files.push(target, `${target.replace(/(\/mod)?\.rs$/, "")}/`)
  }
  return files
}

function memberSources(root, dir) {
  const literals = []
  const platformFiles = []
  const literalsByFile = new Map()
  const walk = (current) => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      if (entry.name === "target" || entry.name === "node_modules") continue
      const path = join(current, entry.name)
      if (entry.isDirectory()) walk(path)
      else if (entry.name.endsWith(".rs")) {
        const source = readFileSync(path, "utf8")
        const file = relative(root, path).split(sep).join("/")
        const named = stringLiterals(source)
        literals.push(...named)
        literalsByFile.set(file, named)
        if (PLATFORM_CODE.test(source)) platformFiles.push(file)
        platformFiles.push(...platformModuleFiles(file, source))
      }
    }
  }
  walk(join(root, dir))
  const platformLiterals = []
  for (const [file, named] of literalsByFile)
    if (platformPath({ dir, platformFiles }, file)) platformLiterals.push(...named)
  return {
    text: literals.join("\n"),
    platformText: platformLiterals.join("\n"),
    platformFiles,
  }
}

export function readWorkspace(root) {
  const members = workspaceMembers(root).map((dir) => ({
    dir,
    manifest: readFileSync(join(root, dir, "Cargo.toml"), "utf8"),
    ...(statSync(join(root, dir)).isDirectory()
      ? memberSources(root, dir)
      : { text: "" }),
  }))
  return workspaceGraph(members)
}

function parseInput(text, jsonl) {
  const lines = text.split("\n").filter((line) => line.trim() !== "")
  if (!jsonl) return lines.map((line) => ({ filename: line.trim() }))
  return lines.map((line) => {
    const file = JSON.parse(line)
    if (!file || typeof file.filename !== "string")
      throw new Error("each changed file needs a filename")
    return file
  })
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const args = process.argv.slice(2)
  const unknown = args.filter(
    (arg) => !["--files-jsonl", "--github-output"].includes(arg),
  )
  if (unknown.length > 0) {
    process.stderr.write(`usage: ci-plan.mjs [--files-jsonl] [--github-output]\n`)
    process.exit(2)
  }
  let input = ""
  process.stdin.setEncoding("utf8")
  for await (const chunk of process.stdin) input += chunk
  const event = process.env.EVENT ?? "pull_request"
  const root =
    relative(process.cwd(), fileURLToPath(new URL("..", import.meta.url))) || "."
  const plan = planChange(
    parseInput(input, args.includes("--files-jsonl")),
    event === "pull_request" ? readWorkspace(root) : null,
    { event, schedule: process.env.SCHEDULE },
  )
  process.stdout.write(`${JSON.stringify(plan, null, 2)}\n`)
  if (args.includes("--github-output")) {
    const output = process.env.GITHUB_OUTPUT
    if (!output) throw new Error("GITHUB_OUTPUT is not set")
    appendFileSync(output, githubOutput(plan))
  }
}
