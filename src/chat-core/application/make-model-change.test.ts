import { expect, it } from "vitest"
import type { ModelReceipt, ModelRequest } from "../model/model-change"
import { makeModelChange, type ModelChangePort } from "./make-model-change"

const request: ModelRequest = {
  selection: { agent: "claude", modelId: "sonnet" },
  attempt: { requestId: "r1", method: "setModel" },
}
const receipt: ModelReceipt = {
  requestId: "r1",
  model: "sonnet",
  approvalMode: "ask",
  effect: "nextTurn",
}

class Refused extends Error {
  constructor(
    readonly uncertain: boolean,
    readonly code?: string,
  ) {
    super("refused")
  }
}

function steps(port: Partial<ModelChangePort<string>> = {}) {
  const seen: string[] = []
  const chat = { isHeld: true }
  const run = makeModelChange(request, {
    held: () => chat.isHeld,
    ask: async () => (seen.push("ask"), receipt),
    confirmed: () => void seen.push("confirmed"),
    readAgain: async () => void seen.push("read"),
    explain: (error) => ({
      code: error instanceof Refused ? error.code : undefined,
      uncertain: !(error instanceof Refused) || error.uncertain,
      failure: (error as Error).name,
    }),
    ...port,
  })
  return { run, seen, letGo: () => void (chat.isHeld = false) }
}

it("[CHATCORE-002|test|confirmed-then-read-then-sent] asks, takes the confirmation, reads the chat, and only then is ready", async () => {
  const { run, seen } = steps()
  expect(await run).toEqual({ state: "confirmed" })
  expect(seen).toEqual(["ask", "confirmed", "read"])
  const unread = steps({ readAgain: () => Promise.reject(new Error()) })
  expect(await unread.run).toMatchObject({ state: "refresh-required" })
})

it("[CHATCORE-002|test|other-answer-is-not-taken] does not take an answer about another request or model", async () => {
  for (const other of [{ requestId: "r2" }, { model: "opus" }]) {
    const { run, seen } = steps({ ask: async () => ({ ...receipt, ...other }) })
    expect(await run).toMatchObject({ state: "unknown", failure: "OtherModelAnswered" })
    expect(seen).toEqual([])
  }
})

it("[CHATCORE-002|test|let-go-while-asking] does nothing more once the message is gone while the gateway is asked", async () => {
  let answer!: (given: ModelReceipt) => void
  let refuse!: (error: Error) => void
  const asking = () =>
    new Promise<ModelReceipt>((resolve, reject) => {
      answer = resolve
      refuse = reject
    })
  const answered = steps({ ask: asking })
  answered.letGo()
  answer(receipt)
  expect(await answered.run).toEqual({ state: "let-go" })
  const refused = steps({ ask: asking })
  refused.letGo()
  refuse(new Refused(false))
  expect(await refused.run).toEqual({ state: "let-go" })
  expect([...answered.seen, ...refused.seen]).toEqual([])
  const before = steps({ held: () => false })
  expect(await before.run).toEqual({ state: "let-go" })
  expect(before.seen).toEqual([])
})

it("[CHATCORE-002|test|let-go-while-reading] does nothing more once the message is gone while the chat is read", async () => {
  for (const outcome of ["read", "failed"]) {
    let finish!: () => void
    let started!: () => void
    const reading = new Promise<void>((resolve) => (started = resolve))
    const { run, letGo } = steps({
      readAgain: () =>
        new Promise<void>((resolve, reject) => {
          finish = outcome === "read" ? resolve : () => reject(new Error())
          started()
        }),
    })
    await reading
    letGo()
    finish()
    expect(await run).toEqual({ state: "let-go" })
  }
  const { run, seen, letGo } = steps({ confirmed: () => letGo() })
  expect(await run).toEqual({ state: "let-go" })
  expect(seen).toEqual(["ask"])
})

it("[CHATCORE-002|test|refused-unknown-and-waiting] tells a refusal, a lost answer and a running turn apart", async () => {
  const after = (error: Error) => steps({ ask: () => Promise.reject(error) }).run
  expect(await after(new Refused(false, "model_unavailable"))).toMatchObject({
    state: "refused",
    code: "model_unavailable",
  })
  expect(await after(new Refused(true))).toMatchObject({ state: "unknown" })
  expect(await after(new Refused(false, "turn_running"))).toMatchObject({
    state: "waiting",
  })
})
