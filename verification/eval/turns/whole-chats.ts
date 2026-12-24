import assert from "node:assert/strict"
import type { SessionView } from "@nessa/client/internal"
import type { AgentFrame } from "../src/api.ts"

export interface Sent {
  readonly chat: string
  readonly name: string
}

export interface Played {
  readonly script: string
  readonly prompt: string
  readonly published: boolean
}

export type ChatRecord = Pick<SessionView, "messages" | "artifacts">

export const promptOf = ({ name }: Pick<Sent, "name">) => `Prompt ${name}.`
export const replyOf = (script: string) => `Reply ${script}.`
export const fileOf = (script: string) => `${script}.md`

const RESUME_NOTICE =
  /^\[(?:Nessa restarted|Your last turn|This message did not reach you)[^\]]*\]\n\n(?:The request was:\n\n)?/
const withoutNotice = (prompt: string) => prompt.replace(RESUME_NOTICE, "")

type Frame = {
  readonly method?: string
  readonly params?: {
    readonly sessionId?: string
    readonly prompt?: readonly { readonly type?: string; readonly text?: string }[]
    readonly update?: {
      readonly sessionUpdate?: string
      readonly toolCallId?: string
      readonly status?: string
      readonly rawInput?: { readonly path?: string }
    }
  }
}

export function scriptsPlayed(
  frames: readonly AgentFrame[],
  scripts: readonly string[],
): readonly Played[] {
  const prompts = new Map<string, string>()
  const calls = new Map<string, Played>()
  for (const { frame } of frames) {
    const { method, params } = frame as Frame
    if (!params?.sessionId) continue
    if (method === "session/prompt")
      prompts.set(
        params.sessionId,
        (params.prompt ?? []).findLast(({ type }) => type === "text")?.text ?? "",
      )
    const { sessionUpdate, toolCallId, status, rawInput } = params.update ?? {}
    if (!toolCallId) continue
    const script = scripts.find((name) => rawInput?.path === `outputs/${fileOf(name)}`)
    if (sessionUpdate === "tool_call" && script)
      calls.set(toolCallId, {
        script,
        prompt: prompts.get(params.sessionId) ?? "",
        published: false,
      })
    const call = calls.get(toolCallId)
    if (call && status === "completed")
      calls.set(toolCallId, { ...call, published: true })
  }
  return [...calls.values()]
}

export function checkWholeChats(
  chats: ReadonlyMap<string, ChatRecord>,
  sent: readonly Sent[],
  scripts: readonly string[],
  played: readonly Played[],
): void {
  for (const each of sent) {
    const inChats = [...chats].flatMap(([chat, { messages }]) =>
      messages
        .filter(
          ({ userText, resumedFrom }) => userText === promptOf(each) && !resumedFrom,
        )
        .map(() => chat),
    )
    assert.deepEqual(inChats, [each.chat], `${promptOf(each)} is in its own chat once`)
  }
  for (const { messages } of chats.values())
    for (const { turnId: executionId, userText, status } of messages) {
      const next = messages.filter(({ resumedFrom }) => resumedFrom === executionId)
      assert.equal(
        next.length,
        status === "completed" ? 0 : 1,
        `${userText} is answered, or carried on once`,
      )
    }
  for (const script of scripts) {
    const calls = played.filter((each) => each.script === script)
    assert.ok(calls.length <= 1, `${script} was played once`)
    const [call] = calls
    const asked = call && withoutNotice(call.prompt)
    const carriedOn = asked !== call?.prompt
    const origin = sent.find((each) => asked === promptOf(each))
    if (call) assert.ok(origin, `${script} was played for a message that was sent`)
    const files = [...chats].flatMap(([chat, { artifacts }]) =>
      (artifacts ?? []).filter(({ name }) => name === fileOf(script)).map(() => chat),
    )
    const replies = [...chats].flatMap(([chat, { messages }]) =>
      messages.flatMap(({ userText, parts }) => {
        const text = parts.map((part) => part.text ?? "").join("")
        return Array.from({ length: text.split(replyOf(script)).length - 1 }, () => ({
          chat,
          userText,
        }))
      }),
    )
    assert.ok(files.length <= 1, `${fileOf(script)} is there at most once`)
    assert.ok(replies.length <= 1, `${replyOf(script)} is there at most once`)
    const answered =
      origin &&
      chats
        .get(origin.chat)
        ?.messages.some(
          ({ userText, resumedFrom, status }) =>
            userText === promptOf(origin) &&
            Boolean(resumedFrom) === carriedOn &&
            status === "completed",
        )
    if (answered) assert.equal(replies.length, 1, `${replyOf(script)} was kept`)
    if (call?.published) assert.equal(files.length, 1, `${fileOf(script)} was kept`)
    for (const chat of files)
      assert.equal(chat, origin?.chat, `${fileOf(script)} is in the chat that made it`)
    for (const reply of replies)
      assert.deepEqual(
        reply,
        origin && { chat: origin.chat, userText: promptOf(origin) },
        `${replyOf(script)} answers the message that asked for it`,
      )
  }
}
