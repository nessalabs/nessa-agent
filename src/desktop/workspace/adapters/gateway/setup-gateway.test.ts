import type {
  SessionWorktreeSetup,
  SessionWorktreeSetupCause,
  SessionWorktreeSetupOutcome,
} from "@nessa/client/internal"
import { answeringClient, losing, type Answers } from "@nessa/client/testing"
import { expect, it, vi } from "vitest"
import { chatsStay } from "../../model/chat-place"
import type { SetupAnswer, SetupTrouble } from "../../model/chat-setup"
import { qualifyEntityId } from "../../model/gateway-id"
import { setupGateway } from "./setup-gateway"

const sessionId = "6f1e7a52-4d0b-4c4e-9f62-6a3b1d2c9e01"
const chat = qualifyEntityId("box", sessionId)
const commands = ["npm ci"]

function fake(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  let last = 0
  const source = setupGateway(
    async () => calls,
    chatsStay,
    () => `request-${++last}`,
  )
  return { source, asked }
}

const ends =
  (outcome: SessionWorktreeSetupOutcome) =>
  ({ requestId }: { requestId: string }) => ({ requestId, outcome })

it("[WTSETUP-007|test|reads-each-state] reads how far a chat's setup is", async () => {
  const of = (setup?: SessionWorktreeSetup) =>
    fake({ "sessions.getSetup": () => (setup ? { setup } : {}) }).source.read(chat)
  expect(await of()).toBeNull()
  expect(await of({ state: "running", commands, step: 0 })).toEqual({
    state: "running",
    commands,
  })
  const causes: [SessionWorktreeSetupCause, SetupTrouble][] = [
    ["tool_missing", "tool-missing"],
    ["lock_file_old", "lock-file-old"],
    ["no_network", "no-network"],
    ["disk_full", "disk-full"],
    ["took_too_long", "took-too-long"],
    ["nessa_stopped", "nessa-stopped"],
    ["unknown", "unknown"],
  ]
  for (const [cause, trouble] of causes)
    expect(await of({ state: "failed", commands, step: 0, cause, said: "no" })).toEqual({
      state: "failed",
      commands,
      at: 0,
      trouble,
      said: "no",
    })
})

it("[WTSETUP-007|test|sends-each-step] sends an answer, another try and a close", async () => {
  const { source, asked } = fake({
    "sessions.answerSetup": ends("done"),
    "sessions.retrySetup": ends("turned_off"),
    "sessions.closeSetup": ends("not_failed"),
  })
  const step = { kind: "answer", commands, allows: true } as const
  const answers: SetupAnswer[] = [
    await source.step(chat, step),
    await source.step(chat, { kind: "again" }),
    await source.step(chat, { kind: "close" }),
  ]
  expect(answers).toEqual(["done", "turned-off", "changed-meanwhile"])
  const request = (each: number) => ({ sessionId, requestId: `request-${each}` })
  expect(asked.map(({ method, params }) => [method, params])).toEqual([
    ["sessions.answerSetup", { ...request(1), commands, allows: true }],
    ["sessions.retrySetup", request(2)],
    ["sessions.closeSetup", request(3)],
  ])
})

it("[WTSETUP-007|test|a-lost-answer] says so when an answer never came", async () => {
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  const { source } = fake({ "sessions.retrySetup": () => Promise.reject(losing()) })
  expect(await source.step(chat, { kind: "again" })).toBe("not-taken")
  expect(warned).toHaveBeenCalled()
  warned.mockRestore()
})
