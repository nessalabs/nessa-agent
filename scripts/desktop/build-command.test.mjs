import assert from "node:assert/strict"
import { resolve } from "node:path"
import test from "node:test"
import { parseBuildArguments, runDesktopBuild } from "./build-command.mjs"

test("parseBuildArguments recognizes --unsigned-updater", () => {
  assert.equal(
    parseBuildArguments(["--target", "aarch64-apple-darwin"]).unsignedUpdater,
    false,
  )
  assert.equal(
    parseBuildArguments(["--unsigned-updater", "--target", "aarch64-apple-darwin"])
      .unsignedUpdater,
    true,
  )
})

test("--unsigned-updater disables bundler updater signing and archives verified macOS .app", () => {
  const calls = []
  const status = runDesktopBuild({
    args: [
      "--unsigned-updater",
      "--target",
      "aarch64-apple-darwin",
      "--bundles",
      "app,dmg",
    ],
    environment: { APPLE_SIGNING_IDENTITY: "Developer ID Application: Nessa" },
    platform: "darwin",
    productName: "Nessa",
    now: () => 1700000000000,
    present: () => false,
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(status, 0)
  assert.equal(calls.length, 4)
  assert.equal(calls[0].command, "pnpm")
  assert.equal(calls[0].args.includes("--unsigned-updater"), false)
  const config = JSON.parse(calls[0].args[calls[0].args.indexOf("--config") + 1])
  assert.equal(config.bundle.createUpdaterArtifacts, false)
  assert.equal(config.bundle.macOS.signingIdentity, "Developer ID Application: Nessa")
  assert.deepEqual(calls[1].args, ["scripts/desktop/notarize-disk-image.mjs"])
  assert.deepEqual(calls[2].args, ["scripts/desktop/verify-macos-bundle.mjs"])
  assert.equal(calls[3].command, "tar")
  const macosDir = resolve("target/aarch64-apple-darwin/release/bundle/macos")
  assert.deepEqual(calls[3].args, [
    "-czf",
    resolve(macosDir, "Nessa.app.tar.gz"),
    "-C",
    macosDir,
    "Nessa.app",
  ])
  assert.equal(calls[3].options.env.COPYFILE_DISABLE, "1")
})

test("--unsigned-updater does not archive macOS .app when verification fails", () => {
  const calls = []
  const status = runDesktopBuild({
    args: [
      "--unsigned-updater",
      "--target",
      "x86_64-apple-darwin",
      "--bundles",
      "app,dmg",
    ],
    environment: {},
    platform: "darwin",
    productName: "Nessa",
    present: () => false,
    spawn(command, args) {
      calls.push({ command, args })
      return { status: args[0] === "scripts/desktop/verify-macos-bundle.mjs" ? 1 : 0 }
    },
  })
  assert.equal(status, 1)
  assert.equal(calls.length, 3)
  assert.equal(
    calls.some((call) => call.command === "tar"),
    false,
  )
})

test("--unsigned-updater disables bundler updater signing on Linux without running tar", () => {
  const calls = []
  const status = runDesktopBuild({
    args: ["--unsigned-updater", "--target", "x86_64-unknown-linux-gnu"],
    environment: {},
    platform: "linux",
    present: () => false,
    spawn(command, args) {
      calls.push({ command, args })
      return { status: 0 }
    },
  })
  assert.equal(status, 0)
  assert.equal(calls.length, 2)
  assert.equal(calls[0].args.includes("--unsigned-updater"), false)
  const config = JSON.parse(calls[0].args[calls[0].args.indexOf("--config") + 1])
  assert.equal(config.bundle.createUpdaterArtifacts, false)
  assert.deepEqual(calls[1].args, ["scripts/desktop/verify-linux-bundle.mjs"])
})
