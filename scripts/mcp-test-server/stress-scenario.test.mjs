import { strict as assert } from "node:assert"
import { test } from "node:test"

import { parseScenario, runSteps, turnFor } from "./scripted-scenario.mjs"
import {
  ISSUE_PLAN,
  ISSUE_SPLIT_TITLE,
  ISSUE_UPDATE,
  ISSUE_UPDATE_BYTES,
  SAYS,
  STRESS,
  issueSaid,
  stressScenario,
} from "./scenarios/stress.mjs"

test("the browser-tab witness reads the conversation's actual window snapshot", () => {
  const scenario = parseScenario(stressScenario())
  assert.deepEqual(turnFor(scenario, STRESS.browserWindow).steps, [
    {
      do: "tool",
      server: "nessa-agents",
      tool: "read_window",
      arguments: {},
      save: "window",
    },
    { do: "text", chunks: [SAYS.window + "${window}"] },
    { do: "end" },
  ])
})

test("stress requests the actual harness's usage-limit frame", () => {
  const scenario = parseScenario(stressScenario())
  assert.deepEqual(turnFor(scenario, STRESS.limit).steps, [{ do: "usage-limit" }])
})

test("stress matches the attachment-only turn by its file, not by text", () => {
  const scenario = parseScenario(stressScenario())
  assert.equal(turnFor(scenario, STRESS.attachmentOnly), null)
  assert.equal(
    turnFor(scenario, "", [{ type: "image", name: STRESS.attachmentOnly }]),
    null,
  )
  assert.deepEqual(
    turnFor(scenario, "", [
      { type: "resource_link", name: `placed-${STRESS.attachmentOnly}.txt` },
    ]).steps,
    [{ do: "text", chunks: [SAYS.attachmentOnly] }, { do: "end" }],
  )
})

test("recursive Stop creates owned work through the selected server and waits for cancellation", async () => {
  const scenario = parseScenario(stressScenario())
  for (const [phrase, message] of [
    [STRESS.parentStop, STRESS.ownedSeed],
    [STRESS.ownedChild, STRESS.wait],
  ]) {
    const calls = []
    const chunks = []
    let waited = false
    const result = await runSteps(turnFor(scenario, phrase).steps, {
      agent: "claude",
      cancelled: () => false,
      openCall: () => null,
      clearCall: () => {},
      toolId: () => "tool",
      messageId: () => "message",
      update: (update) => {
        if (update.sessionUpdate === "agent_message_chunk")
          chunks.push(update.content.text)
      },
      callTool: async (args, server) => {
        calls.push({ args, server })
        return {
          structuredContent:
            calls.length === 1
              ? { threadId: "owned-thread" }
              : { executionId: "owned-execution" },
        }
      },
      untilCancelled: async () => {
        waited = true
      },
    })
    assert.deepEqual(
      calls.map((each) => each.server),
      ["nessa-agents", "nessa-agents"],
    )
    assert.equal(calls[0].args.name, "create_thread")
    assert.equal(calls[1].args.name, "send_message")
    assert.deepEqual(calls[1].args.arguments, { threadId: "owned-thread", message })
    assert.equal(chunks.join(""), `${SAYS.owned}owned-thread owned-execution`)
    assert.equal(waited, true)
    assert.equal(result.stopReason, "cancelled")
  }
  const waiting = turnFor(scenario, STRESS.wait)
  assert.deepEqual(waiting.steps, [
    { do: "text", chunks: [SAYS.waiting] },
    { do: "wait-cancel" },
  ])
  assert.deepEqual(
    turnFor(scenario, STRESS.ownedSeed).steps,
    [{ do: "text", chunks: ["Owned child seed completed"] }, { do: "end" }],
    "the agent-authored seed must not relay agent tools; person admission starts ownedChild",
  )
})

/** Runs `phrase`'s turn on `text` against `answer(name, arguments)`; its calls and what it said. */
async function issueTurn(phrase, text, answer) {
  const scenario = parseScenario(stressScenario())
  const calls = []
  const chunks = []
  const turn = turnFor(scenario, text)
  assert.equal(turn.when, phrase)
  const result = await runSteps(turn.steps, {
    agent: "claude",
    cancelled: () => false,
    openCall: () => null,
    clearCall: () => {},
    toolId: () => `tool-${calls.length}`,
    messageId: () => "message",
    update: (update) => {
      if (update.sessionUpdate === "agent_message_chunk") chunks.push(update.content.text)
    },
    callTool: async (args, server) => {
      calls.push({ server, name: args.name, arguments: args.arguments })
      const value = answer(args.name, args.arguments)
      return { structuredContent: value, isError: Object.hasOwn(value, "error") }
    },
    saved: new Map([["prompt", { text, arguments: argumentsIn(text) }]]),
  })
  return { calls, said: chunks.join(""), result }
}

const argumentsIn = (text) => {
  const at = text.indexOf(" args:")
  return at < 0 ? {} : JSON.parse(text.slice(at + 6, text.indexOf(" :args")))
}

test("the issue work turn writes each change at the version it read, on nessa-issues", async () => {
  const issueId = `iss_${"a".repeat(32)}`
  const answers = {
    my_issues: () => ({ issues: [{ issueId, version: 3, yourRole: "lead" }] }),
    read_issue: (() => {
      let reads = 0
      return () => ({
        issue: { issueId, version: (reads += 1) === 1 ? 3 : 4 },
        entries: [],
      })
    })(),
    post_to_issue: (args) => ({ entryId: `ent_${args.intent}`, issueId, at: 1 }),
    move_issue: () => ({ issueId, status: "review", version: 4 }),
    split_issue: () => ({ issueId: `iss_${"b".repeat(32)}` }),
    read_text: () => ({ text: "whole", bytes: 5 }),
  }
  const { calls, said, result } = await issueTurn(
    STRESS.issueWork,
    `${STRESS.issueWork} r3 s1`,
    (name, args) => answers[name](args),
  )
  assert.equal(result.stopReason, "end_turn")
  assert.ok(calls.every((call) => call.server === "nessa-issues"))
  assert.deepEqual(
    calls.map((call) => call.name),
    [
      "my_issues",
      "read_issue",
      "post_to_issue",
      "post_to_issue",
      "move_issue",
      "read_issue",
      "split_issue",
      "read_text",
    ],
  )
  assert.deepEqual(calls[1].arguments, { issueId })
  assert.deepEqual(calls[2].arguments, { issueId, body: ISSUE_PLAN, intent: "plan" })
  assert.equal(Buffer.byteLength(calls[3].arguments.body), ISSUE_UPDATE_BYTES)
  assert.equal(calls[3].arguments.body, ISSUE_UPDATE)
  assert.deepEqual(calls[4].arguments, { issueId, version: 3, to: "review" })
  assert.deepEqual(calls[6].arguments, { issueId, version: 4, title: ISSUE_SPLIT_TITLE })
  const back = issueSaid(said, SAYS.issueWorked)
  assert.deepEqual(back.big, { entryId: "ent_update", issueId, at: 1 })
  assert.deepEqual(back.moved, { issueId, status: "review", version: 4 })
  assert.deepEqual(back.text, { text: "whole", bytes: 5 })
  assert.equal(back.mine.issues[0].issueId, issueId)
})

test("a late issue turn says its refusals back instead of failing", async () => {
  const issueId = `iss_${"c".repeat(32)}`
  const text = `${STRESS.issueLate} r4 args:${JSON.stringify({ issueId, version: 7 })} :args s1`
  const { calls, said, result } = await issueTurn(STRESS.issueLate, text, (name) =>
    name === "post_to_issue" ? { error: "issue_not_found" } : { error: "issue_stale" },
  )
  assert.equal(result.stopReason, "end_turn")
  assert.deepEqual(calls[0].arguments, { issueId, body: "A late note." })
  assert.deepEqual(calls[1].arguments, { issueId, version: 7, to: "working" })
  const back = issueSaid(said, SAYS.issueLate)
  assert.deepEqual(back.post, { error: "issue_not_found" })
  assert.deepEqual(back.move, { error: "issue_stale" })
  assert.deepEqual(back.asked, { issueId, version: 7 })
})
