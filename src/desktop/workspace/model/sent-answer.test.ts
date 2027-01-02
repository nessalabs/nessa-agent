import { expect, it } from "vitest"
import { quotedMessageText } from "../../../conversation"
import { withKeysNamed } from "../../secrets/model/named-text"
import { sentAnswer } from "./sent-answer"
import type { TurnMessage } from "./transcript"

const answer: TurnMessage = {
  id: "m",
  role: "user",
  at: 0,
  parts: [{ kind: "text", text: "Hold. Until Monday" }],
  answered: { askId: "a", question: "Ship it?", options: ["Ship", "Hold"], picked: 1 },
}

it("[WINASK-007|test|one-card-for-the-answer] names the option and the note", () => {
  expect(sentAnswer(answer)?.choices).toEqual([
    { key: "a", values: ["1"], ownWords: "Until Monday" },
  ])
})

it("[WINASK-007|test|one-card-for-the-answer] leaves out what an agent is told about a key", () => {
  const text = withKeysNamed("Deploy with $DEPLOY_KEY", [], ["DEPLOY_KEY"])
  const { picked: _, ...answered } = answer.answered!
  expect(
    sentAnswer({ ...answer, parts: [{ kind: "text", text }], answered })?.choices[0]
      ?.ownWords,
  ).toBe("Deploy with $DEPLOY_KEY")
})

it.each<[string, Partial<TurnMessage>]>([
  ["no answer", { answered: undefined }],
  ["a file", { localImages: [{ kind: "file" } as never] }],
  [
    "an attachment",
    { parts: [...answer.parts, { kind: "attachments", content: [] } as never] },
  ],
  [
    "a quote",
    {
      parts: [
        { kind: "text", text: quotedMessageText([{ quote: "A", comment: "" }], "Hold") },
      ],
    },
  ],
  ["words from another chat", { personWords: [{ turnId: "t", text: "Hold" }] }],
  ["an agent", { agent: { sessionId: "s", turnId: "t" } as never }],
  ["a plugin", { plugin: "notes" }],
  ["an app", { app: { server: "s", tool: "t" } as never }],
])("[WINASK-007|test|stays-a-message] stays a message with %s", (_, extra) => {
  expect(sentAnswer({ ...answer, ...extra })).toBeUndefined()
})
