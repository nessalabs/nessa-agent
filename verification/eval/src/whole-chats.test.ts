import assert from "node:assert/strict"
import { describe, test } from "node:test"
import {
  checkWholeChats,
  scriptsPlayed,
  type ChatRecord,
  type Played,
} from "../turns/whole-chats.ts"

const SENT = { chat: "a", name: "m0" }
const PLAYED: Played = { script: "f0", prompt: "Prompt m0.", published: true }

const turn = (executionId: string, userText: string, text = "", more: object = {}) => ({
  turnId: executionId,
  userText,
  status: "completed",
  parts: [{ text }],
  ...more,
})
const chat = (messages: readonly unknown[], files: readonly string[] = []) =>
  ({ messages, artifacts: files.map((name) => ({ name })) }) as unknown as ChatRecord
const answered = turn("1", "Prompt m0.", "Reply f0.")
const cut = turn("1", "Prompt m0.", "", { status: "cancelled" })
const carriedOn = turn("2", "Prompt m0.", "Mock reply.", { resumedFrom: "1" })

const check = (a: ChatRecord, b: ChatRecord = chat([]), played = [PLAYED]) =>
  checkWholeChats(
    new Map([
      ["a", a],
      ["b", b],
    ]),
    [SENT],
    ["f0"],
    played,
  )

describe("whole chats", () => {
  test("a message answered once beside its file is whole", () => {
    check(chat([answered], ["f0.md"]))
  })
  test("a turn cut off before it published and carried on is whole", () => {
    check(chat([cut, carriedOn]), chat([]), [{ ...PLAYED, published: false }])
  })

  const NOTICES = [
    "[Nessa restarted while you were working on this request, so your last turn was cut off before it finished. Some of it may already be done: check the current state before repeating any step, then carry on. If the work is already finished, say so and stop.]\n\nThe request was:\n\n",
    "[Nessa restarted before this message reached you, so it is sent again now. Check the current state first: earlier work may have changed it.]\n\n",
    "[Your last turn on this request ended early because the agent failed, so it is sent again now. Some of it may already be done: check the current state before repeating any step, then carry on. If the work is already finished, say so and stop.]\n\nThe request was:\n\n",
    "[This message did not reach you because the agent failed before it could, so it is sent again now. Check the current state first: earlier work may have changed it.]\n\n",
  ]
  for (const notice of NOTICES) {
    const again = { ...PLAYED, prompt: `${notice}Prompt m0.` }
    const resumed = turn("2", "Prompt m0.", "Reply f0.", { resumedFrom: "1" })
    test(`a turn carried on that made its file is whole: ${notice.slice(0, 40)}`, () => {
      check(chat([cut, resumed], ["f0.md"]), chat([]), [again])
    })
    test(`negative control: its lost reply is caught: ${notice.slice(0, 40)}`, () => {
      assert.throws(
        () => check(chat([cut, carriedOn], ["f0.md"]), chat([]), [again]),
        assert.AssertionError,
      )
    })
    test(`negative control: words nobody sent are caught: ${notice.slice(0, 40)}`, () => {
      assert.throws(
        () =>
          check(chat([cut, resumed], ["f0.md"]), chat([]), [
            { ...again, prompt: `${notice}Prompt m9.` },
          ]),
        assert.AssertionError,
      )
    })
  }

  const broken: readonly (readonly [string, ChatRecord, ChatRecord?])[] = [
    ["a lost message", chat([], ["f0.md"])],
    ["a doubled message", chat([answered, turn("2", "Prompt m0.")], ["f0.md"])],
    ["a message in another chat", chat([]), chat([answered], ["f0.md"])],
    ["a cut-off turn nobody carried on", chat([cut], ["f0.md"])],
    [
      "a turn carried on twice",
      chat([cut, carriedOn, { ...carriedOn, turnId: "3" }], ["f0.md"]),
    ],
    ["a doubled reply", chat([turn("1", "Prompt m0.", "Reply f0.Reply f0.")], ["f0.md"])],
    ["a completed turn's lost reply", chat([turn("1", "Prompt m0.")], ["f0.md"])],
    ["a doubled file", chat([answered], ["f0.md", "f0.md"])],
    ["a published file that was lost", chat([answered])],
    ["a file in another chat", chat([answered]), chat([], ["f0.md"])],
    [
      "a reply under another message",
      chat([turn("1", "Prompt m0."), turn("2", "Other.", "Reply f0.")], ["f0.md"]),
    ],
    [
      "a reply and its file in another chat",
      chat([turn("1", "Prompt m0.")]),
      chat([turn("2", "Other.", "Reply f0.")], ["f0.md"]),
    ],
  ]
  for (const [what, a, b] of broken)
    test(`negative control: ${what} is caught`, () => {
      assert.throws(() => check(a, b), assert.AssertionError)
    })

  test("a script belongs to the prompt its own session last received", () => {
    const frame = (method: string, params: object) => ({
      seq: 1,
      direction: "sent" as const,
      frame: { method, params },
    })
    const prompt = (sessionId: string, text: string) =>
      frame("session/prompt", { sessionId, prompt: [{ type: "text", text }] })
    const update = (sessionId: string, fields: object) =>
      frame("session/update", { sessionId, update: { toolCallId: "c", ...fields } })
    const call = update("x", {
      sessionUpdate: "tool_call",
      status: "pending",
      rawInput: { path: "outputs/f0.md" },
    })
    const frames = [prompt("x", "Prompt m0."), prompt("y", "Prompt m1."), call]
    const done = update("x", { sessionUpdate: "tool_call_update", status: "completed" })
    assert.deepEqual(scriptsPlayed(frames, ["f0"]), [{ ...PLAYED, published: false }])
    assert.deepEqual(scriptsPlayed([...frames, done], ["f0"]), [PLAYED])
  })
  test("a script belongs to the message being answered, not to the history before it", () => {
    const text = (words: string) => ({ type: "text", text: words })
    const frames = [
      {
        method: "session/prompt",
        params: {
          sessionId: "x",
          prompt: [text("Earlier: Prompt old."), text("Prompt m0.")],
        },
      },
      {
        method: "session/update",
        params: {
          sessionId: "x",
          update: {
            sessionUpdate: "tool_call",
            toolCallId: "c",
            status: "completed",
            rawInput: { path: "outputs/f0.md" },
          },
        },
      },
    ].map((frame) => ({ seq: 1, direction: "sent" as const, frame }))
    const played = scriptsPlayed(frames, ["f0"])
    assert.deepEqual(played, [PLAYED])
    checkWholeChats(
      new Map([["a", chat([turn("0", "Prompt old."), answered], ["f0.md"])]]),
      [{ chat: "a", name: "old" }, SENT],
      ["f0"],
      played,
    )
  })
  test("negative control: a script played for no message that was sent is caught", () => {
    assert.throws(
      () => check(chat([answered], ["f0.md"]), chat([]), [{ ...PLAYED, prompt: "" }]),
      assert.AssertionError,
    )
  })
})
