import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import test from "node:test"

import {
  MESSAGES_BUNDLE,
  MESSAGES_EXECUTABLE,
  assembleMessagesBundle,
} from "./messages-bundle.mjs"

test("the messages helper is an app of its own, so macOS gives it access and not Nessa", (t) => {
  const target = mkdtempSync(join(tmpdir(), "nessa-messages-bundle-"))
  t.after(() => rmSync(target, { recursive: true, force: true }))
  const triple = "aarch64-apple-darwin"
  mkdirSync(join(target, triple, "release"), { recursive: true })
  writeFileSync(join(target, triple, "release/nessa-messages"), "helper")
  const ran = []
  const out = join(target, "runtime")
  const bundle = assembleMessagesBundle({
    out,
    environment: { CARGO_TARGET_DIR: target, TAURI_ENV_TARGET_TRIPLE: triple },
    run: (command, args) => ran.push([command, args]),
  })
  assert.equal(bundle, join(out, "Nessa Messages.app"))
  assert.deepEqual(ran, [
    ["cargo", ["build", "-p", "nessa-messages-helper", "--release", "--target", triple]],
    [
      "codesign",
      [
        "--force",
        "--sign",
        "-",
        "--options",
        "runtime",
        "--entitlements",
        resolve("src-tauri/Entitlements.messages.plist"),
        bundle,
      ],
    ],
  ])
  const made = (path) => readFileSync(join(bundle, "Contents", path), "utf8")
  assert.equal(made(`MacOS/${MESSAGES_EXECUTABLE}`), "helper")
  const plist = made("Info.plist")
  assert.match(plist, /<string>so\.nessa\.app\.messages<\/string>/)
  assert.match(plist, /<key>NSAppleEventsUsageDescription<\/key>/)
  assert.match(plist, /<key>LSUIElement<\/key>\s*<true\/>/)
})

test("the server looks for the helper where its folder carries it", () => {
  const place = readFileSync("crates/nessa-messages-helper/src/place.rs", "utf8")
  assert.ok(place.includes(`"${MESSAGES_BUNDLE}/Contents/MacOS/${MESSAGES_EXECUTABLE}"`))
})

test("the Mac guide drags, asks and clears the helper that is packed", () => {
  const macos = "src-tauri/src/permission_grant"
  const read = (path) => readFileSync(path, "utf8")
  assert.ok(
    read(`${macos}/application/bundle.rs`).includes(
      `"Contents/Resources/runtime/${MESSAGES_BUNDLE}"`,
    ),
  )
  assert.ok(
    read(`${macos}/infrastructure/macos/messages.rs`).includes(
      `"Contents/MacOS/${MESSAGES_EXECUTABLE}"`,
    ),
  )
  assert.ok(read(`${macos}/infrastructure/mod.rs`).includes('"{}.messages"'))
  const { permissions } = JSON.parse(read("protocol/defaults/macos-permissions.json"))
  const helpers = permissions.filter(({ probe }) => probe === "messages-helper")
  assert.deepEqual(
    helpers.map(({ holder }) => holder),
    [MESSAGES_EXECUTABLE],
  )
  assert.equal(permissions.filter(({ holder }) => holder).length, helpers.length)
})
