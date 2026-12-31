import { prepareSubmission, type PreparedSubmission } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"

import { SubmissionRefusedError } from "../../conversation/application/ports"
import { scenarioEffects } from "../../conversation/adapters/scenario/effects"
import type { PlaceScreen } from "../application/screen-card"
import { offersScreen } from "./panel-screen"

const SESSION = "00000000-0000-4000-8000-000000000001"
const receipt = { sessionId: SESSION, turnId: "turn" }

const message = (more: Partial<Parameters<typeof prepareSubmission>[0]> = {}) =>
  prepareSubmission({
    sessionId: SESSION,
    turnId: "turn",
    requestId: "request",
    mode: "queued",
    text: "where is the button?",
    ...more,
  })

function panel(opened: PlaceScreen | null) {
  const submit = vi.fn(async (_: PreparedSubmission) => receipt as never)
  const place = {
    open: vi.fn(async (_turn: string, _chat: string) => opened),
    over: vi.fn(async (_turn: string) => {}),
  }
  const effects = offersScreen({ ...scenarioEffects("echo"), submit }, () => place)
  return { submit, place, effects }
}

const notes = { app: "Notes", reach: "point" } as const

it("[ONSCREEN-032|test|offers-to-point] a message written in the panel lets its turn point on the screen", async () => {
  const { effects, place, submit } = panel(notes)
  await effects.submit(message())
  expect(place.open).toHaveBeenCalledExactlyOnceWith("turn", SESSION)
  expect(submit.mock.calls[0]?.[0]).toMatchObject({ turnId: "turn", screen: notes })
  expect(place.over).not.toHaveBeenCalled()
})

it("[ONSCREEN-032|test|leaves-a-hold-alone] keeps what holding the keys offers, and the offer of a running turn", async () => {
  const { effects, place, submit } = panel(notes)
  const screen = { app: "Mail", reach: "all" } as const
  await effects.submit(message({ screen }))
  await effects.submit(message({ mode: "steering" }))
  expect(place.open).not.toHaveBeenCalled()
  expect(submit.mock.calls.map(([sent]) => sent.screen)).toEqual([screen, undefined])
})

it("[ONSCREEN-032|test|sends-anyway] sends the message without the screen when there is none", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const { effects, place, submit } = panel(null)
  await effects.submit(message())
  place.open.mockRejectedValueOnce(new Error("no host"))
  await effects.submit(message())
  expect(submit.mock.calls.map(([sent]) => sent.screen)).toEqual([undefined, undefined])
  const nowhere = offersScreen({ ...scenarioEffects("echo"), submit }, () => null)
  await nowhere.submit(message())
  expect(submit).toHaveBeenCalledTimes(3)
})

it("[ONSCREEN-032|test|lets-go] lets the screen go when the message is not taken", async () => {
  const { effects, place, submit } = panel(notes)
  submit.mockRejectedValueOnce(new Error("no answer"))
  await expect(effects.submit(message())).rejects.toThrow("no answer")
  expect(place.over).not.toHaveBeenCalled()
  submit.mockRejectedValueOnce(new SubmissionRefusedError("invalid-request"))
  await expect(effects.submit(message())).rejects.toThrow("invalid-request")
  expect(place.over).toHaveBeenCalledExactlyOnceWith("turn")
})
