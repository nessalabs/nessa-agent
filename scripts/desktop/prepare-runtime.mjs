import { execFileSync } from "node:child_process"
import {
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { dirname, join } from "node:path"

import { materializeBinLinks } from "./materialize-bin-links.mjs"
import { precompressAssetsSync } from "./precompress-web.mjs"
import { runtimeFingerprint, verifyRuntimeFingerprint } from "./runtime-fingerprint.mjs"

// Each harness and the package it exists to pin are named explicitly. Reading
// whichever dependency happens to come first would silently change the runtime
// identity when a harness gains another dependency.
const HARNESSES = {
  "claude-acp": "@agentclientprotocol/claude-agent-acp",
  "codex-acp": "@agentclientprotocol/codex-acp",
}

function validatePreparedRuntime(out, executables) {
  for (const name of [
    ...executables,
    "models.json",
    "NODE-LICENSE",
    join("web", WEB_PAGE),
  ]) {
    const path = join(out, name)
    const stat = lstatSync(path)
    if (!stat.isFile() || stat.size === 0)
      throw new Error(`Desktop runtime output is not a nonempty file: ${name}`)
  }
  if (process.platform !== "win32")
    for (const name of executables) {
      if ((lstatSync(join(out, name)).mode & 0o111) === 0)
        throw new Error(`Desktop runtime output is not executable: ${name}`)
    }
  for (const name of Object.keys(HARNESSES)) {
    for (const file of ["package.json", "package-lock.json"])
      if (!lstatSync(join(out, name, file)).isFile())
        throw new Error(`Desktop runtime harness is missing ${name}/${file}`)
    const bin = join(out, name, "node_modules/.bin")
    const launchers = readdirSync(bin)
    if (launchers.length === 0)
      throw new Error(`Desktop runtime harness has no launchers: ${name}`)
    for (const launcher of launchers) {
      if (!lstatSync(join(bin, launcher)).isFile())
        throw new Error(`Desktop runtime harness launcher was not materialized: ${name}`)
    }
  }
}

const WEB_PAGE = "desktop.html"
const WEB_ASSETS = "assets"

/**
 * Copy the built window (every page `pnpm build` makes in `dist/`, among them
 * `desktop.html`, and the assets beside them) into the runtime's `web/`, which
 * a gateway started with `--runtime` serves to a browser, each page at its
 * own name, and each asset in the smallest coding the browser accepts
 * (`precompress-web.mjs`). A missing build is refused, never skipped,
 * so a runtime that should serve the window always does.
 */
export function requireWebBundle(dist) {
  const page = join(dist, WEB_PAGE)
  if (!existsSync(page) || !lstatSync(page).isFile())
    throw new Error(
      `The desktop window is not built: ${page} is missing. Run \`pnpm build\` first.`,
    )
  const assets = join(dist, WEB_ASSETS)
  if (!existsSync(assets) || !lstatSync(assets).isDirectory())
    throw new Error(`The desktop window build has no ${WEB_ASSETS}/ directory`)
  return { page, assets }
}

export function copyWebBundle({ dist, out }) {
  const { assets } = requireWebBundle(dist)
  const web = join(out, "web")
  mkdirSync(web, { recursive: true })
  for (const name of readdirSync(dist))
    if (name.endsWith(".html") && lstatSync(join(dist, name)).isFile())
      cpSync(join(dist, name), join(web, name))
  cpSync(assets, join(web, WEB_ASSETS), { recursive: true })
  precompressAssetsSync(join(web, WEB_ASSETS))
}

/** Read the native Rust target without guessing it from Node's platform names. */
export function rustHostTarget(versionOutput) {
  const host = versionOutput.match(/^host: (.+)$/m)?.[1]
  if (!host) throw new Error("rustc did not report its host target")
  return host
}

/**
 * Assemble the platform-independent part of a desktop runtime. The active
 * platform adapter supplies Node and performs the final checks its package requires.
 */
export function assembleDesktopRuntime({
  root,
  out,
  executables,
  expectedHostTarget,
  requestedTarget,
  prepareNode,
  finalizeExecutables,
  environment = process.env,
  run = execFileSync,
}) {
  const host = rustHostTarget(run("rustc", ["-vV"], { encoding: "utf8" }))
  if (expectedHostTarget && host !== expectedHostTarget)
    throw new Error(
      `Desktop runtime requires the native Rust target ${expectedHostTarget}`,
    )
  if (requestedTarget && requestedTarget !== host)
    throw new Error("Build the desktop runtime on the target architecture")
  if (existsSync(out) && !lstatSync(out).isDirectory())
    throw new Error("Desktop runtime output must be an owned directory")
  requireWebBundle(join(root, "dist"))

  // From this point onward a failure belongs to this preparation attempt. An
  // earlier manifest must not make its old tree look like the result.
  rmSync(join(out, "manifest.json"), { force: true })

  // Terminals need the pinned libghostty-vt (scripts/terminal/ghostty.sh).
  // The helper is its own cargo invocation so the archive is not linked into nessa.
  const terminals = Boolean(environment.PTY_RUNTIME_GHOSTTY_SOURCE)
  if (terminals) {
    run(
      "cargo",
      ["build", "--release", "-p", "nessa-terminal-helper", "--features", "engine"],
      { cwd: root, stdio: "inherit" },
    )
    run("scripts/terminal/assert-server-omits-ghostty.sh", [], {
      cwd: root,
      stdio: "inherit",
    })
  }
  run(
    "cargo",
    [
      "build",
      "--release",
      "-p",
      "nessa-server",
      ...(terminals ? ["--features", "nessa-server/terminals"] : []),
      "-p",
      "nessa-mcp",
    ],
    { cwd: root, stdio: "inherit" },
  )
  const metadata = JSON.parse(
    run("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  )
  if (typeof metadata.target_directory !== "string")
    throw new Error("cargo metadata did not report its target directory")
  const produced = [executables.gateway, executables.mcp]
  if (terminals) produced.push("nessa-terminal-helper")
  for (const name of produced) {
    if (!existsSync(join(metadata.target_directory, "release", name)))
      throw new Error(`cargo did not produce the desktop runtime executable: ${name}`)
  }

  mkdirSync(dirname(out), { recursive: true })
  const stage = mkdtempSync(join(dirname(out), ".runtime-prepare-"))
  try {
    for (const name of produced)
      cpSync(join(metadata.target_directory, "release", name), join(stage, name))

    const nodeVersion = prepareNode({ executable: executables.node, out: stage })
    if (typeof nodeVersion !== "string" || nodeVersion.length === 0)
      throw new Error("Node preparation did not report its version")
    const harnesses = {}
    for (const [name, pinned] of Object.entries(HARNESSES)) {
      const harness = join(stage, name)
      mkdirSync(harness, { recursive: true })
      for (const file of ["package.json", "package-lock.json"])
        cpSync(join(root, "crates/nessa-sdk/harnesses", name, file), join(harness, file))
      run(
        "npm",
        [
          "ci",
          "--omit=dev",
          "--omit=optional",
          "--ignore-scripts",
          "--no-audit",
          "--no-fund",
        ],
        {
          cwd: harness,
          stdio: "inherit",
        },
      )
      materializeBinLinks(join(harness, "node_modules"))
      const harnessManifest = JSON.parse(
        readFileSync(join(harness, "package.json"), "utf8"),
      )
      const version = harnessManifest.dependencies?.[pinned]
      if (!version) throw new Error(`${name} no longer pins ${pinned}`)
      harnesses[name] = version
    }
    cpSync(join(root, "crates/nessa-sdk/data/models.json"), join(stage, "models.json"))
    copyWebBundle({ dist: join(root, "dist"), out: stage })

    const staged = [executables.node, ...produced]
    finalizeExecutables({ executables: staged, out: stage })
    validatePreparedRuntime(stage, staged)
    const fingerprint = runtimeFingerprint(stage)
    const manifest = {
      node: nodeVersion,
      claudeAcp: harnesses["claude-acp"],
      codexAcp: harnesses["codex-acp"],
      target: host,
      fingerprint,
    }
    writeFileSync(join(stage, "manifest.json"), JSON.stringify(manifest, null, 2))
    rmSync(out, { recursive: true, force: true })
    renameSync(stage, out)
    verifyRuntimeFingerprint(out)
    return manifest
  } finally {
    rmSync(stage, { recursive: true, force: true })
  }
}
