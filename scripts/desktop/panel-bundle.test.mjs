import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join, resolve } from "node:path"
import test from "node:test"

import {
  PANEL_BINARY,
  PANEL_BUNDLE,
  PANEL_EXECUTABLE,
  devPanelBuildArguments,
  stagedPanelBundle,
  panelBinaryPath,
  panelBuildArguments,
  panelConfig,
  panelInfoPlist,
  panelPlistKeys,
} from "./panel-bundle.mjs"

test("the helper's Info.plist hides it from the Dock under its own identifier and Nessa's version", () => {
  const config = panelConfig("src-tauri")
  const nessa = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))
  const plist = panelInfoPlist({
    config,
    extraKeys: panelPlistKeys(readFileSync("src-tauri/panel/Info.plist", "utf8")),
  })
  assert.match(plist, /<key>LSUIElement<\/key>\s*<true\/>/)
  assert.match(
    plist,
    /<key>CFBundleIdentifier<\/key>\s*<string>so\.nessa\.app\.panel<\/string>/,
  )
  assert.match(plist, /<key>CFBundleExecutable<\/key>\s*<string>Nessa Panel<\/string>/)
  assert.ok(plist.includes(`<string>${nessa.version}</string>`))
  assert.ok(plist.includes("<key>NSMicrophoneUsageDescription</key>"))
  assert.ok(plist.includes("<key>NSAppleEventsUsageDescription</key>"))
})

test("the helper is built for the target and profile Tauri is building", () => {
  assert.deepEqual(
    panelBuildArguments({ target: "aarch64-apple-darwin", debug: false }),
    [
      "build",
      "-p",
      "nessa-app",
      "--bin",
      "nessa-panel",
      "--release",
      "--target",
      "aarch64-apple-darwin",
    ],
  )
  assert.deepEqual(panelBuildArguments({ debug: true }), [
    "build",
    "-p",
    "nessa-app",
    "--bin",
    "nessa-panel",
  ])
  assert.equal(
    panelBinaryPath({
      targetDirectory: "/t",
      target: "x86_64-apple-darwin",
      debug: false,
    }),
    join("/t", "x86_64-apple-darwin", "release", "nessa-panel"),
  )
  assert.equal(
    panelBinaryPath({ targetDirectory: "/t", debug: true }),
    join("/t", "debug", "nessa-panel"),
  )
})

test("a panel Info.plist without a dict is refused", () => {
  assert.throws(() => panelPlistKeys("<plist/>"), /no <dict>/)
})

test("a dev run builds the helper for the target tauri dev was given", () => {
  assert.deepEqual(devPanelBuildArguments({ target: "aarch64-apple-darwin" }).slice(-2), [
    "--target",
    "aarch64-apple-darwin",
  ])
  assert.deepEqual(
    devPanelBuildArguments({ release: true, target: "aarch64-apple-darwin" }).slice(-3),
    ["--release", "--target", "aarch64-apple-darwin"],
  )
})

test("the helper is staged and packaged under the effective cargo target directory", () => {
  assert.equal(
    stagedPanelBundle({ CARGO_TARGET_DIR: "/tmp/t" }, "/repo"),
    join(resolve("/repo", "/tmp/t"), "panel-bundle", "Nessa Panel.app"),
  )
  assert.equal(
    stagedPanelBundle({}, "/repo"),
    join("/repo", "target", "panel-bundle", "Nessa Panel.app"),
  )
  assert.equal(
    stagedPanelBundle({ CARGO_TARGET_DIR: "out" }, "/repo"),
    join(resolve("/repo", "out"), "panel-bundle", "Nessa Panel.app"),
  )
})

test("a dev run builds the helper against the dev server, like tauri dev builds Nessa", () => {
  assert.deepEqual(devPanelBuildArguments(), [
    "build",
    "-p",
    "nessa-app",
    "--bin",
    "nessa-panel",
    "--no-default-features",
  ])
})

test("the helper's bundle layout is the one the app looks for", () => {
  const link = readFileSync("src-tauri/src/app_link/mod.rs", "utf8")
  assert.ok(link.includes(`pub const PANEL_BUNDLE: &str = "${PANEL_BUNDLE}";`))
  assert.ok(
    link.includes(`pub const PANEL_BUNDLE_EXECUTABLE: &str = "${PANEL_EXECUTABLE}";`),
  )
  assert.ok(link.includes(`pub const PANEL_BINARY: &str = "${PANEL_BINARY}";`))
})
