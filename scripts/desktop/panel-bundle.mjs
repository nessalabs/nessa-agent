import { execFileSync } from "node:child_process"
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { pathToFileURL } from "node:url"

import { DEVELOPMENT_IDENTITY } from "./development-identity.mjs"
import { signingArguments, signingIdentity } from "./runtime-signing.mjs"

export const PANEL_BUNDLE = "Nessa Panel.app"
export const PANEL_EXECUTABLE = "Nessa Panel"
export const PANEL_BINARY = "nessa-panel"
export const PANEL_STAGING = "panel-bundle"

export function panelPlistKeys(plist) {
  const body = /<dict>([\s\S]*)<\/dict>/.exec(plist)
  if (!body) throw new Error("panel/Info.plist has no <dict>")
  return body[1].trim()
}

export function appInfoPlist({ config, executable, extraKeys }) {
  const entries = [
    ["CFBundleDevelopmentRegion", "en"],
    ["CFBundleDisplayName", config.productName],
    ["CFBundleExecutable", executable],
    ["CFBundleIconFile", "icon.icns"],
    ["CFBundleIdentifier", config.identifier],
    ["CFBundleInfoDictionaryVersion", "6.0"],
    ["CFBundleName", config.productName],
    ["CFBundlePackageType", "APPL"],
    ["CFBundleShortVersionString", config.version],
    ["CFBundleVersion", config.version],
    ["LSMinimumSystemVersion", config.bundle.macOS.minimumSystemVersion],
  ]
  const lines = entries.map(
    ([key, value]) => `  <key>${key}</key>\n  <string>${escapeXml(value)}</string>`,
  )
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">',
    '<plist version="1.0">',
    "<dict>",
    ...lines,
    `  ${extraKeys}`,
    "</dict>",
    "</plist>",
    "",
  ].join("\n")
}

export const panelInfoPlist = ({ config, extraKeys }) =>
  appInfoPlist({ config, executable: PANEL_EXECUTABLE, extraKeys })

function escapeXml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
}

export function stageApp({
  bundle,
  executable,
  binary,
  plist,
  tauri,
  entitlements,
  hardened,
  environment,
  run,
}) {
  rmSync(bundle, { recursive: true, force: true })
  mkdirSync(join(bundle, "Contents/MacOS"), { recursive: true })
  mkdirSync(join(bundle, "Contents/Resources"), { recursive: true })
  copyFileSync(binary, join(bundle, "Contents/MacOS", executable))
  copyFileSync(
    join(tauri, "icons/icon.icns"),
    join(bundle, "Contents/Resources/icon.icns"),
  )
  writeFileSync(join(bundle, "Contents/Info.plist"), plist)
  const identity =
    signingIdentity(environment.APPLE_SIGNING_IDENTITY) ??
    signingIdentity(environment.NESSA_RUNTIME_SIGNING_IDENTITY)
  const development = environment[DEVELOPMENT_IDENTITY]
  run(
    "codesign",
    signingArguments(bundle, { identity, development, entitlements, hardened }),
    { stdio: "inherit" },
  )
  process.stdout.write(`→ ${executable} assembled at ${bundle}\n`)
  return bundle
}

export function panelConfig(tauri, read = (path) => readFileSync(path, "utf8")) {
  const nessa = JSON.parse(read(join(tauri, "tauri.conf.json")))
  const panel = JSON.parse(read(join(tauri, "panel/tauri.conf.json")))
  return { ...panel, version: nessa.version }
}

export function panelBuildArguments({ target, debug }) {
  return [
    "build",
    "-p",
    "nessa-app",
    "--bin",
    PANEL_BINARY,
    ...(debug ? [] : ["--release"]),
    ...(target ? ["--target", target] : []),
  ]
}

export function devPanelBuildArguments({ target, release } = {}) {
  return [
    "build",
    "-p",
    "nessa-app",
    "--bin",
    PANEL_BINARY,
    "--no-default-features",
    ...(release ? ["--release"] : []),
    ...(target ? ["--target", target] : []),
  ]
}

export function panelTargetDirectory(environment, root) {
  const configured = environment.CARGO_TARGET_DIR?.trim()
  return configured ? resolve(root, configured) : join(root, "target")
}

export const PANEL_BUNDLE_FILE = `Library/LoginItems/${PANEL_BUNDLE}`

export function stagedPanelBundle(environment, root) {
  return join(panelTargetDirectory(environment, root), PANEL_STAGING, PANEL_BUNDLE)
}

export function panelBinaryPath({ targetDirectory, target, debug }) {
  return join(
    targetDirectory,
    ...(target ? [target] : []),
    debug ? "debug" : "release",
    PANEL_BINARY,
  )
}

export function assemblePanelBundle({
  root = resolve(import.meta.dirname, "../.."),
  environment = process.env,
  run = execFileSync,
} = {}) {
  const target = environment.TAURI_ENV_TARGET_TRIPLE?.trim() || undefined
  const debug = environment.TAURI_ENV_DEBUG === "true"
  const targetDirectory = panelTargetDirectory(environment, root)
  run("cargo", panelBuildArguments({ target, debug }), { cwd: root, stdio: "inherit" })

  const tauri = join(root, "src-tauri")
  const config = panelConfig(tauri)
  const bundle = stagedPanelBundle(environment, root)
  return stageApp({
    bundle,
    executable: PANEL_EXECUTABLE,
    binary: panelBinaryPath({ targetDirectory, target, debug }),
    plist: panelInfoPlist({
      config,
      extraKeys: panelPlistKeys(readFileSync(join(tauri, "panel/Info.plist"), "utf8")),
    }),
    tauri,
    entitlements: join(tauri, "Entitlements.plist"),
    environment,
    run,
  })
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) assemblePanelBundle()
