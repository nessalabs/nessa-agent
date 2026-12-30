import { expect, it } from "vitest"
import { isFollowedInChat } from "./followed"
import type { Turn, UserTurn } from "./types"

const said = (turnId: string, more: Partial<UserTurn> = {}): UserTurn => ({
  id: turnId,
  turnId,
  from: "user",
  content: [],
  receipt: "delivered",
  ...more,
})
const answered = (turnId: string): Turn => ({
  id: `answer-${turnId}`,
  turnId,
  from: "assistant",
  text: "",
  parts: [],
})
const isFollowed = (...later: Turn[]) =>
  isFollowedInChat(
    [{ turns: [said("other")] }, { turns: [said("ask"), answered("ask"), ...later] }],
    "ask",
  )

it("[ONSCREEN-022|test|newer-message] only a newer message of the person's that the gateway took answers a reply", () => {
  expect(isFollowed(said("next"))).toBe(true)
  expect(isFollowed(said("next", { receipt: "accepted" }))).toBe(true)
  expect(isFollowed()).toBe(false)
  expect(isFollowed(answered("next"))).toBe(false)
  for (const receipt of ["sending", "queued", "unknown", "failed"] as const)
    expect(isFollowed(said("next", { receipt }))).toBe(false)
  const agent = { kind: "agent" } as unknown as NonNullable<UserTurn["agent"]>
  for (const more of [
    { agent },
    { plugin: "timer" },
    { steeringTarget: "ask" },
    { mode: "steering" },
  ] as const)
    expect(isFollowed(said("next", more))).toBe(false)
  expect(isFollowedInChat([{ turns: [said("next"), said("ask")] }], "ask")).toBe(false)
  expect(isFollowedInChat([{ turns: [said("next")] }], "ask")).toBe(false)
})
