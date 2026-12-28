import { execFileSync } from "node:child_process"
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, dirname, join, resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { linuxBundleArchitecture, linuxBundles } from "./bundle-architecture.mjs"
import { verifyRuntimeFingerprint } from "./runtime-fingerprint.mjs"
import { verifyRuntimeLayout } from "./runtime-layout.mjs"
import { PANEL_BINARY } from "./panel-bundle.mjs"

export const REQUIRED_DEB_PACKAGES = ["libwebkit2gtk-4.1-0", "libayatana-appindicator3-1"]

export const APP_HOST = "nessa-app-host"

export function dependencyClauses(field) {
  return field
    .split(",")
    .map((clause) =>
      clause
        .split("|")
        .map((alternative) => alternative.trim().split(/[\s(:]/, 1)[0])
        .filter(Boolean),
    )
    .filter((clause) => clause.length > 0)
}

export function missingDependencies(field, required) {
  const declared = new Set(dependencyClauses(field).flat())
  return required.filter((name) => !declared.has(name))
}

export function builtPackage(candidates, startedAt, pattern) {
  if (!Number.isFinite(startedAt))
    throw new Error(`The build's start is not a time: ${startedAt}`)
  const since = Math.floor(startedAt / 1000) * 1000
  const built = candidates.filter(({ modified }) => modified >= since)
  if (built.length !== 1)
    throw new Error(
      `Expected one ${pattern} written by this build, found ` +
        `${built.length === 0 ? "none" : built.map(({ name }) => name).join(", ")}`,
    )
  return built[0].name
}

export function packageBuiltIn(bundle, pattern, startedAt) {
  const directory = resolve(bundle, dirname(pattern))
  const [prefix, suffix] = basename(pattern).split("*")
  const entries = readdirSync(directory)
    .filter((name) => name.startsWith(prefix) && name.endsWith(suffix))
    .map((name) => ({ name, modified: statSync(join(directory, name)).mtimeMs }))
  return join(directory, builtPackage(entries, startedAt, basename(pattern)))
}

export function buildSelection(environment) {
  const selected = environment.NESSA_BUILD_BUNDLES
  const started = environment.NESSA_BUILD_STARTED
  if (!selected || !started)
    throw new Error("Run through `pnpm app:build`, which says what it built and when.")
  if (selected !== "deb")
    throw new Error(`This check verifies the .deb alone, not: ${selected}`)
  return { started: Number(started) }
}

function withScratch(action) {
  const scratch = mkdtempSync(join(tmpdir(), "nessa-bundle-"))
  try {
    return action(scratch)
  } finally {
    rmSync(scratch, { recursive: true, force: true })
  }
}

function dpkgDeb(run, args, options) {
  try {
    return run("dpkg-deb", args, options)
  } catch (error) {
    if (error.code === "ENOENT")
      throw new Error(
        "Verifying a .deb needs dpkg-deb, which this host does not have. " +
          "Build it on Debian or Ubuntu.",
        { cause: error },
      )
    throw error
  }
}

export function verifyDeb(path, { productName, run = execFileSync }) {
  const field = dpkgDeb(run, ["--field", path, "Depends"], { encoding: "utf8" })
  const missing = missingDependencies(field, REQUIRED_DEB_PACKAGES)
  if (missing.length > 0)
    throw new Error(
      `${path} does not declare ${missing.join(", ")} (Depends: ${field.trim()})`,
    )
  withScratch((scratch) => {
    dpkgDeb(run, ["--extract", path, scratch], { stdio: "inherit" })
    const runtime = join(scratch, "usr/lib", productName, "runtime")
    verifyRuntimeFingerprint(runtime)
    verifyRuntimeLayout(runtime, "linux")
    for (const binary of [APP_HOST, PANEL_BINARY])
      if (!existsSync(join(scratch, "usr/bin", binary)))
        throw new Error(`${path} does not hold usr/bin/${binary}`)
  })
  console.error(`  verified ${path}`)
}

function main() {
  const { started } = buildSelection(process.env)
  const root = resolve(import.meta.dirname, "../..")
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  )
  const target = process.env.NESSA_BUILD_TARGET
  const bundle = target
    ? resolve(metadata.target_directory, target, "release/bundle")
    : resolve(metadata.target_directory, "release/bundle")
  const config = JSON.parse(readFileSync(resolve(root, "src-tauri/tauri.conf.json")))
  const patterns = linuxBundles(
    config.productName,
    "*",
    linuxBundleArchitecture(target, process.arch),
  )
  const product = { productName: config.productName }
  verifyDeb(packageBuiltIn(bundle, patterns.deb, started), product)
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()
