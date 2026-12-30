import { expect, it } from "vitest"
import { nothingHeard, type DictationPhase } from "../../../dictation/model/dictation"
import { dictationOnPill } from "./dictation-pill"

function scene(phase: DictationPhase, title: string | null = "Fix the build") {
  const did: string[] = []
  const source = dictationOnPill({
    dictation: {
      snapshot: () => ({
        phase,
        sessionId: phase === "idle" ? null : "s1",
        heard: nothingHeard,
        startedAt: 0,
        model: null,
      }),
      subscribe: () => () => {},
      done: () => did.push("done"),
      cancel: () => did.push("cancel"),
    },
    title: () => title,
    onTitles: () => () => {},
    showChat: (sessionId) => did.push(`show ${sessionId}`),
  })
  return { source, did }
}

it("shows only while something can be lost by going away", () => {
  const shown = (["idle", "getting", "asking", "listening", "finishing"] as const).filter(
    (phase) => scene(phase).source.view() !== null,
  )
  expect(shown).toEqual(["listening", "finishing"])
  expect(scene("listening").source.view()).toMatchObject({
    picture: { phase: "dictating", title: "Fix the build" },
    chatShown: true,
  })
  expect(scene("listening", " ").source.view()?.picture.title).toBe("New chat")
})

it("passes on only its own presses", () => {
  const { source, did } = scene("listening")
  for (const press of ["done", "end", "mute", "cancel", "open"] as const)
    source.press(press)
  expect(did).toEqual(["done", "cancel", "show s1"])
})
