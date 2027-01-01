import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

const read = (path) => readFileSync(path, "utf8")

test("the server asks the packed Nessa.app, and no other app is packed for it", () => {
  const { mainBinaryName } = JSON.parse(read("src-tauri/tauri.conf.json"))
  assert.ok(
    read("crates/nessa-messages-helper/src/place.rs").includes(
      `"Contents/MacOS/${mainBinaryName}"`,
    ),
  )
  const handed = /"(NESSA_MAC_APP)"/
  assert.match(read("src-tauri/src/gateway/infrastructure/macos.rs"), handed)
  assert.match(read("crates/nessa-server/src/composition/text_messages.rs"), handed)
})

test("macOS says why Nessa asks for Messages, and every permission is for Nessa", () => {
  assert.match(
    read("src-tauri/Info.plist"),
    /<key>NSAppleEventsUsageDescription<\/key>\s*<string>[^<]*send a text[^<]*<\/string>/,
  )
  const { permissions } = JSON.parse(read("protocol/defaults/macos-permissions.json"))
  assert.deepEqual(
    permissions.filter(({ holder }) => holder),
    [],
  )
})
