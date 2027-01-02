import assert from "node:assert/strict"
import test from "node:test"
import { whatIsWrong } from "./reading.mjs"

const box = { role: "AXTextArea", text: "Message" }
const says = (text) => ({ role: "AXStaticText", text })

test("a window with its message box and no word of a lost connection is fine", () => {
  assert.equal(whatIsWrong([box, says("Claude isn’t installed")], [says("New chat")]), "")
})

test("a window that stays covered after the server is back is not connected", () => {
  assert.notEqual(whatIsWrong([says("Connecting")], []), "")
  assert.notEqual(whatIsWrong([], []), "")
  assert.notEqual(whatIsWrong([box, says("Connecting")], []), "")
})

test("the words of the panel count too", () => {
  for (const text of [
    "Connecting to the local server…",
    "Reconnecting to the local server…",
    "Reconnecting…",
    "Starting…",
    "Not connected",
  ])
    assert.equal(whatIsWrong([box], [says(text)]), text)
})
