import { useEffect, useState } from "react"
import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import { ClockProvider } from "../../../clock"
import { drawOnCanvas } from "../adapters/browser/phone-picture"
import type { PictureEnd, SimulatorsSource } from "../application/ports"
import type { AgentUse } from "../model/agent-touch"
import { folds } from "../model/glide"
import type { Held } from "../model/held"
import type { Phone, PhonesListed } from "../model/phones"
import { samplePhones, sampleSimulators } from "../testing"
import { SimulatorView } from "./simulator-view"

export default {
  title: "Shared/Simulator",
  about:
    "A phone beside a chat: off, starting, on, what is still missing on this Mac, and what is said when something goes wrong.",
  widths: [1280, 700, 420],
} satisfies Feature

function Shown({
  make,
  beside,
  uses,
}: {
  make: () => SimulatorsSource
  beside?: string
  uses?: AgentUse
}) {
  const [source] = useState(make)
  const [at, setAt] = useState(beside)
  const [agentUse, setAgentUse] = useState<AgentUse>()
  useEffect(() => {
    if (!uses) return
    const later = setTimeout(() => setAgentUse(uses), 300)
    return () => clearTimeout(later)
  }, [uses])
  return (
    <SimulatorView
      here={{ source, draw: drawOnCanvas }}
      isChatKnown
      beside={at}
      agentUse={agentUse}
      onBeside={async ({ phoneId }) => {
        setAt(phoneId)
        return true
      }}
      onTurnedOff={() => setAt(undefined)}
      onPhoto={() => "Added to your message"}
      onPointed={() => "Added to your message"}
    >
      {({ toolbar, page }) => (
        <div style={{ height: 720, display: "flex", flexDirection: "column" }}>
          <div className="artifact-toolbar" style={{ height: 56, flex: "none" }}>
            {toolbar}
          </div>
          {page}
        </div>
      )}
    </SimulatorView>
  )
}

const never = () => new Promise<never>(() => {})

function showing(
  mac: Partial<PhonesListed> = {},
  changed: Partial<SimulatorsSource> | (() => Partial<SimulatorsSource>) = {},
  beside?: string,
  uses?: AgentUse,
  held?: Partial<Held>,
): State {
  const make = () => ({
    ...sampleSimulators({ after: () => {}, mac, held }),
    ...(typeof changed === "function" ? changed() : changed),
  })
  return {
    render: () => (
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <Shown make={make} beside={beside} uses={uses} />
      </ClockProvider>
    ),
  }
}

const withPower = (power: Phone["power"], ...also: readonly Phone[]) => ({
  phones: [
    ...samplePhones.map((phone) =>
      phone.phoneId === "17" ? { ...phone, power } : phone,
    ),
    ...also,
  ],
})

export const Off = showing()
export const Starting = showing(withPower("starting"))
export const On = showing(withPower("on"), {}, "17")
export const AgentTapped: State = {
  ...showing(withPower("on"), {}, "17", {
    number: 1,
    tool: "tap",
    sent: [
      { name: "x", value: 6_000 },
      { name: "y", value: 4_000 },
    ],
  }),
  play: async ({ find }: PlayContext) => {
    await find(".agent-arrow")
  },
}
const records = async ({ find }: PlayContext) => {
  const button = await find("[aria-label='Record a video for the message']:enabled")
  button.click()
  await find(".phone-recording")
}
export const Recording: State = {
  ...showing(withPower("on"), {}, "17"),
  play: records,
}
const points = async ({ find }: PlayContext) => {
  const button = await find("[aria-label='Point at something for the message']:enabled")
  button.click()
  const screen = await find("[data-pointing]")
  await new Promise((done) => setTimeout(done, 100))
  for (let steps = 0; steps < 4; steps += 1) {
    screen.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
    )
    await new Promise((done) => setTimeout(done, 30))
  }
  await find(".phone-pointed")
}
export const Pointing: State = {
  ...showing(withPower("on"), {}, "17"),
  play: points,
}
export const Look: State = {
  ...showing(withPower("on"), {}, "17"),
  play: async ({ find }) => {
    const button = await find("[aria-label='Light, dark and text size']")
    button.focus()
    button.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  },
}
export const TurningOff = showing(withPower("stopping"), {}, "17")
export const Tablet = showing(
  { phones: samplePhones.map((phone) => ({ ...phone, power: "on" })) },
  {},
  "pad",
)
const allOn = {
  phones: samplePhones.map((phone) => ({ ...phone, power: "on" as const })),
}
const heldAs = (phoneId: string, held: Partial<Held>) =>
  showing(allOn, {}, phoneId, undefined, held)
export const Lying = heldAs("17", { orientation: "landscape_left" })
const duoOnly = (power: Phone["power"]) => ({
  phones: samplePhones
    .filter(({ phoneId }) => phoneId === "duo")
    .map((phone) => ({ ...phone, power })),
})
export const FoldOff = showing(duoOnly("off"), {}, "duo")
export const FoldStarting = showing(duoOnly("starting"), {}, "duo")
export const FoldClosed = heldAs("duo", { hinge: 0 })
export const FoldSlid: State = {
  ...heldAs("duo", { hinge: 180 }),
  play: async ({ canvas, find }) => {
    await find(".phone-fold-slider")
    canvas.querySelector<HTMLElement>("[aria-label='Closed']")?.click()
  },
}
export const FoldRecording: State = {
  ...heldAs("duo", { hinge: 180 }),
  play: records,
}
export const FoldPointing: State = {
  ...heldAs("duo", { hinge: 130 }),
  play: points,
}
export const FoldAjar = heldAs("duo", { hinge: 32 })
export const FoldHalf = heldAs("duo", { hinge: 92 })
export const FoldBook = heldAs("duo", { hinge: 130 })
export const FoldOpen = heldAs("duo", { hinge: 180 })
export const FoldOpenLying = heldAs("duo", {
  hinge: 180,
  orientation: "landscape_left",
})
export const HomeButton = showing(
  withPower("off", {
    phoneId: "se",
    name: "iPhone SE (3rd generation)",
    system: "iOS 18.6",
    power: "on",
  }),
  {},
  "se",
)
export const NoPhoneYet = showing({ phones: [], missing: "phone" })
export const NotAMac = showing({ phones: [], missing: "mac" })
export const IntelMac = showing({ phones: [], missing: "silicon" })
export const OldMacOS = showing({ phones: [], missing: "macos" })
export const NoXcode = showing({ phones: [], missing: "xcode" })
export const XcodeNeverOpened = showing({ phones: [], missing: "xcode_opened" })
export const NoSystem = showing({ phones: [], missing: "system" })
export const LittleSpace = showing({
  phones: [],
  missing: "system",
  freeMegabytes: 6_200,
})
export const Downloading = showing({
  phones: [],
  missing: "system",
  install: { part: "system", percent: 37 },
})
export const DownloadStopped = showing({
  phones: [],
  missing: "system",
  install: { part: "system", failed: "The internet connection was lost." },
})
export const NoNode = showing({ missing: "node" })
export const Looking = showing({}, { list: never })
export const NotAllowed = showing(
  {},
  { list: async () => ({ ok: false, why: "denied" }) },
)
export const NoAnswer = showing(
  {},
  { list: async () => ({ ok: false, why: "unanswered" }) },
)
const pictureEnds = (why: PictureEnd) =>
  showing(
    withPower("on"),
    {
      watch: (_, reader) => {
        reader.ended(why)
        return { close: () => {} }
      },
    },
    "17",
  )
export const PictureStopped = pictureEnds("lost")
export const PictureNotAllowed = pictureEnds("denied")
const sample = sampleSimulators({ after: () => {}, mac: withPower("on") })
export const PictureStoppedInApp = showing(
  withPower("on"),
  {
    watch: (phoneId, reader) =>
      sample.watch(phoneId, {
        ...reader,
        draw: async (packet) => {
          await reader.draw(packet)
          if (packet.kind !== "how") reader.ended("lost")
        },
      }),
  },
  "17",
)
const touchesOnceOff = (phoneId: string, held?: Partial<Held>): State => {
  return {
    ...showing(
      allOn,
      () => {
        let checks = 0
        return {
          input: async () => ({ ok: false, why: "touchOff" }),
          repair: async () => {
            checks += 1
            return checks === 1 ? { ok: true, value: undefined } : never()
          },
        }
      },
      phoneId,
      undefined,
      held,
    ),
    play: async ({ find }) => {
      const lock = await find("[aria-label='Lock or wake']")
      await find(held ? ".phone-fold[data-bent=spread]" : "[data-picture=shown]")
      await new Promise((done) => setTimeout(done, folds.ms * 2))
      lock.click()
      await find(".phone-starting")
    },
  }
}
export const TouchComingBack = touchesOnceOff("17")
export const FoldTouchComingBack = touchesOnceOff("duo", { hinge: 180 })
export const GettingReady = showing(withPower("on"), { repair: never }, "17")
export const FoldGettingReady = showing(allOn, { repair: never }, "duo")
export const GettingThePicture = showing(
  withPower("on"),
  { watch: () => ({ close: () => {} }) },
  "17",
)
export const TouchTakenAgain = showing(
  withPower("on"),
  { repair: async () => ({ ok: false, why: "touchOff" }) },
  "17",
)
export const OnWithoutHelper = showing(
  { ...withPower("on"), missing: "helper" },
  { install: never },
  "17",
)
const refusing = showing(
  {},
  {
    start: async () => ({
      ok: false,
      why: "failed",
      words:
        "Unable to boot device because it cannot be located on disk. The device’s data is no longer present at /Users/you/Library/Developer/CoreSimulator/Devices",
    }),
  },
)

export const DidNotStart: State = {
  ...refusing,
  play: async ({ canvas }) => {
    const start = canvas.querySelector<HTMLElement>(".phone-start")
    start?.click()
  },
}
