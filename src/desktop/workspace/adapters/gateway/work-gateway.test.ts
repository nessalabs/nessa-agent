import type { SessionWorkOutcome } from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it, vi } from "vitest"
import { chatsStay } from "../../model/chat-place"
import type { WorkObstacle } from "../../model/chat-work"
import { qualifyEntityId } from "../../model/gateway-id"
import { workGateway } from "./work-gateway"

const sessionId = "6f1e7a52-4d0b-4c4e-9f62-6a3b1d2c9e01"
const chat = qualifyEntityId("box", sessionId)

function fake(answers: Answers) {
  const gateways: string[] = []
  const { calls, asked } = answeringClient(answers)
  const source = workGateway(
    async (gatewayId) => {
      gateways.push(gatewayId)
      return calls
    },
    chatsStay,
    () => "request-1",
  )
  return { source, gateways, asked }
}

const outcome = (outcome: SessionWorkOutcome, files: string[] = [], truncated = false) =>
  fake({
    "sessions.addWork": () => ({ requestId: "request-1", outcome, files, truncated }),
  })

it("[WORKCARD-002|test|sends-one-request] asks the chat's own gateway", async () => {
  const work = {
    into: "main",
    canAdd: true,
    canUndo: false,
    combining: false,
    unsolved: [],
  }
  const { source, gateways, asked } = fake({
    "sessions.getWork": () => ({ work }),
    "sessions.undoWork": () => ({
      requestId: "request-1",
      outcome: "done",
      files: [],
      truncated: false,
    }),
  })
  expect(await source.read(chat)).toEqual(work)
  expect(await source.change(chat, "undo")).toBe("settled")
  expect(gateways).toEqual(["box", "box"])
  expect(asked.map(({ method, params }) => [method, params])).toEqual([
    ["sessions.getWork", { sessionId }],
    ["sessions.undoWork", { sessionId, requestId: "request-1" }],
  ])
})

it("[WORKCARD-001|test|nothing-to-do] knows a chat without a worktree of its own", async () => {
  expect(await fake({ "sessions.getWork": () => ({}) }).source.read(chat)).toBeNull()
})

it("[WORKCARD-003|test|every-outcome-is-named] names each outcome that changed nothing", async () => {
  const named: readonly [SessionWorkOutcome, WorkObstacle | null][] = [
    ["done", null],
    ["nothing_new", null],
    ["nothing_to_undo", null],
    ["no_worktree", null],
    ["other_repository", "other-repository"],
    ["worktree_unfinished", "worktree-unfinished"],
    ["worktree_unreadable", "worktree-unreadable"],
    ["worktree_on_other_branch", "worktree-on-other-branch"],
    ["conflict", "conflict"],
    ["combining", null],
    ["open_edits", "open-edits"],
    ["branch_gone", "branch-gone"],
    ["branch_in_use", "branch-in-use"],
    ["branch_moving", "branch-moving"],
    ["project_unfinished", "project-unfinished"],
    ["being_set_up", "being-set-up"],
  ]
  for (const [told, why] of named)
    expect(await outcome(told, ["a.txt"], true).source.change(chat, "add")).toEqual(
      why === null ? "settled" : { why, files: ["a.txt"], more: true },
    )
})

it("[WORKCARD-003|test|no-answer][WORKCARD-003|test|refused-for-another-reason] tells a chat at work from a change that got no answer", async () => {
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  const failing = (error: Error) =>
    fake({ "sessions.addWork": () => Promise.reject(error) }).source.change(chat, "add")
  expect(await failing(refusing("turn_running"))).toMatchObject({ why: "at-work" })
  expect(warned).not.toHaveBeenCalled()
  for (const error of [
    losing(),
    refusing("temporarily_unavailable", { applied: "unknown" }),
  ])
    expect(await failing(error)).toMatchObject({ why: "unconfirmed" })
  expect(await failing(refusing("temporarily_unavailable"))).toMatchObject({
    why: "not-taken",
  })
  expect(warned).toHaveBeenCalledTimes(3)
  warned.mockRestore()
})
