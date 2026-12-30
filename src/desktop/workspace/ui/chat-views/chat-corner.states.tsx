import { useEffect, useRef, useState } from "react"
import type { Feature, State } from "@nessalabs/lightbox"
import { Provider } from "react-redux"
import { ClockProvider } from "../../../../clock"
import { drawOnCanvas } from "../../../simulators/adapters/browser/phone-picture"
import { samplePhones, sampleSimulators } from "../../../simulators/testing"
import { SimulatorsContext } from "../../../simulators/ui/simulators-context"
import type { Held } from "../../../simulators/model/held"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { emptyTranscript, type Message } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { Conversation } from "../panes/conversation"

const said = (id: string, role: "user" | "agent", words: string): Message => ({
  id,
  role,
  parts: [{ kind: "text", text: words }],
  at: 0,
})
const messages: readonly Message[] = [
  said("1", "user", "The Reminders switch is too close to the edge. Can you fix it?"),
  said(
    "2",
    "agent",
    "It is 6 points from the edge, because the row leaves out the page margin. I gave the row the same margin as the others, so the switch now lines up with the list above it.",
  ),
  said("3", "user", "Try it on a phone, in light and dark."),
  said(
    "4",
    "agent",
    "I’ll start an iPhone 17, open Reminders, turn the switch on and off, and then do the same in dark mode.",
  ),
]

export default {
  title: "Workspace/Live view in a chat",
  about:
    "The phone beside a chat, small and live above the message box. Its frame shows while it is pointed at.",
  widths: [1100, 640],
} satisfies Feature

function Shown({ phoneId, held }: { phoneId: string; held?: Partial<Held> }) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  const here = useRef({
    source: sampleSimulators({
      after: () => {},
      mac: { phones: samplePhones.map((each) => ({ ...each, power: "on" as const })) },
      held,
    }),
    draw: drawOnCanvas,
  })
  useEffect(() => {
    void (async () => {
      const source = fakeSource()
      const made = testStore(source)
      await made.dispatch(loadWorkspace())
      made.dispatch(followWorkspace())
      made.dispatch(openSession({ sessionId: "a" }))
      await settle()
      const phone = samplePhones.find((each) => each.phoneId === phoneId)
      const transcript = {
        ...emptyTranscript("a"),
        messages,
        revision: 1_001,
        companions: [
          { appId: null, view: "simulator", at: phoneId, title: phone?.name ?? "" },
        ],
      }
      source.emit({ kind: "transcript", transcript })
      await settle()
      setStore(made)
    })()
  }, [phoneId])
  if (!store) return null
  return (
    <Provider store={store}>
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <SimulatorsContext value={here.current}>
          <div style={{ height: 720, display: "flex", flexDirection: "column" }}>
            <Conversation sessionId="a" onHeadingVisible={() => {}} />
          </div>
        </SimulatorsContext>
      </ClockProvider>
    </Provider>
  )
}

async function appears(canvas: HTMLElement) {
  for (let tries = 0; tries < 200; tries++) {
    if (canvas.querySelector(".corner-view[data-shown]")) return
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error("the live view never appeared")
}

function showing(phoneId: string, held?: Partial<Held>, isPointedAt = false): State {
  return {
    render: () => <Shown phoneId={phoneId} held={held} />,
    play: async ({ canvas }) => {
      await appears(canvas)
      if (isPointedAt) canvas.querySelector<HTMLElement>(".corner-view-open")?.focus()
      await new Promise((resolve) => setTimeout(resolve, 500))
    },
  }
}

export const Phone = showing("17")
export const PointedAt = showing("17", undefined, true)
export const OnItsSide = showing("17", { turn: 270, orientation: "landscape_left" })
export const Tablet = showing("pad")
export const FoldingClosed = showing("duo", { hinge: 0 })
export const FoldingOpen = showing("duo", { hinge: 180 })
export const FoldingHalfOpen = showing("duo", { hinge: 90 })
