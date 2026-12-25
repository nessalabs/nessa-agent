import assert from "node:assert/strict"
import test from "node:test"
import { linesOf, saidIn } from "./outside-server.mjs"

const bytes = (text) => new TextEncoder().encode(text)

async function read(chunks) {
  const events = []
  for await (const event of linesOf(chunks)) events.push(event)
  return events
}

test("an answer is read by line, wherever its pieces are cut", async () => {
  const answer = bytes('{"text":"Grüße"}\n{"ended":"completed"}\n')
  for (const size of [1, 2, 7, answer.length]) {
    const chunks = []
    for (let at = 0; at < answer.length; at += size)
      chunks.push(answer.slice(at, at + size))
    assert.deepEqual(await read(chunks), [{ text: "Grüße" }, { ended: "completed" }])
  }
})

test("an answer that stops in the middle of a line is refused", async () => {
  await assert.rejects(read([bytes('{"text":"a"}\n{"ended"')]), /middle of a line/)
})

test("what the agent said leaves out everything else", () => {
  const events = [{ text: "a" }, { skipped: true }, { text: "b" }, { ended: "completed" }]
  assert.equal(saidIn(events), "ab")
})
