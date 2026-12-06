import assert from "node:assert/strict"
import test from "node:test"
import { judge } from "./tenancy-race.mjs"

const put = (revision, change = {}) => ({
  expected: revision > 1 ? revision - 1 : null,
  organization: "org-acme",
  state: "serving",
  epoch: revision,
  answer: "committed",
  revision,
  ...change,
})
const row = (commit) => ({
  organization: commit.organization,
  state: commit.state,
  epoch: commit.epoch,
  revision: commit.revision,
})

test("a legal history holds", () => {
  const history = [put(1), put(2), put(3, { state: "gone" })]
  assert.deepEqual(judge(history, row(history[2]), 0), [])
})

test("a killed writer may leave one revision unreported", () => {
  const history = [put(1), put(3)]
  assert.deepEqual(judge(history, row(history[1]), 1), [])
  assert.equal(judge(history, row(history[1]), 0).length, 1)
  assert.deepEqual(judge([put(1)], row(put(2)), 1), [])
  assert.equal(judge([put(1)], row(put(2)), 0).length, 1)
})

test("each broken rule is found", () => {
  const broken = [
    [put(1), put(1)],
    [put(1), put(2, { expected: null })],
    [put(1, { state: "gone" }), put(2)],
    [put(1), put(2, { organization: "org-intruder" })],
    [put(1, { epoch: 5 }), put(2, { epoch: 4 })],
    [put(1), { ...put(2), answer: "terminal", revision: null }],
    [put(1), { ...put(2), answer: "organization", revision: null }],
  ]
  for (const history of broken) {
    const last = history.filter((each) => each.answer === "committed").at(-1)
    assert.notDeepEqual(judge(history, row(last), 0), [], JSON.stringify(history))
  }
  assert.notDeepEqual(judge([put(1)], { ...row(put(1)), state: "suspended" }, 0), [])
  assert.notDeepEqual(judge([], null, 0), [])
})
