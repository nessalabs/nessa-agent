import assert from "node:assert/strict"
import test from "node:test"
import { whatIsWrong } from "./reading.mjs"

const box = { role: "AXTextArea", text: "Message" }
const says = (text) => ({ role: "AXStaticText", text })
const panel = [says("New chat")]

test("a window with its message box and no word of a lost connection is fine", () => {
  assert.equal(whatIsWrong([box, says("Claude isn’t installed")], panel), "")
})

test("a window that stays covered after the server is back is not connected", () => {
  assert.notEqual(whatIsWrong([says("Connecting")], panel), "")
  assert.notEqual(whatIsWrong([], panel), "")
  assert.notEqual(whatIsWrong([box, says("Connecting")], panel), "")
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

test("a panel that could not be read is not a connected one", () => {
  assert.notEqual(whatIsWrong([box], []), "")
})
