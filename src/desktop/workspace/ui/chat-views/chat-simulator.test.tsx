// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import type { SimulatorsSource } from "../../../simulators/application/ports"
import { sampleSimulators } from "../../../simulators/testing"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import type { Companion } from "../../model/companion"
import { emptyTranscript } from "../../model/transcript"
import { selectComposerQuotes } from "../../adapters/store/selectors"
import { fakeSource, settle, testStore } from "../../testing"
import { ChatSimulator } from "./chat-simulator"

let root: Root

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", Observer)
  root = createRoot(document.body.appendChild(document.createElement("div")))
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const companion = { appId: null, view: "simulator" }
const iphone: Companion = { ...companion, at: "17", title: "iPhone 17" }

async function open(standing: readonly Companion[], isPadOn = false) {
  const source: SimulatorsSource = {
    ...sampleSimulators({ after: (_, run) => run() }),
    watch: (_, reader) => {
      void reader.draw({ kind: "still", bytes: Uint8Array.of(1) })
      return { close: () => {} }
    },
  }
  if (standing.length > 0) await source.start("17")
  if (isPadOn) await source.start("pad")
  const fake = fakeSource()
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  const transcript = { ...emptyTranscript("a"), companions: standing, revision: 1001 }
  fake.emit({ kind: "transcript", transcript })
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <ChatSimulator
            sessionId="a"
            companion={companion}
            here={{
              source,
              draw: () => ({
                draw: async () => {},
                photo: async () => undefined,
                film: () => undefined,
                close: () => {},
              }),
            }}
            frame={{
              onClose: () => {},
              sidebarHidden: false,
              onSidebarHiddenChange: () => {},
              sideChat: undefined,
              container: null,
            }}
          />
        </ClockProvider>
      </Provider>,
    ),
  )
  await act(settle)
  const stands = (companions: readonly Companion[], revision: number) =>
    act(async () => {
      const transcript = { ...emptyTranscript("a"), companions, revision }
      fake.emit({ kind: "transcript", transcript })
      await settle()
    })
  return Object.assign(fake, { stands, store })
}

function heldWrites(fake: Awaited<ReturnType<typeof open>>) {
  const writes: { companion: Companion; answer: () => Promise<void> }[] = []
  vi.spyOn(fake, "setCompanion").mockImplementation(
    (_, companion) =>
      new Promise((done) => {
        writes.push({ companion, answer: () => act(async () => done()) })
      }),
  )
  return writes
}

it("[SIMVIEW-023|test|added,no-room] puts what was pointed at in the message as a quote, and says when there is no room", async () => {
  const { store } = await open([iphone])
  const point = async () => {
    await act(async () =>
      document
        .querySelector<HTMLElement>("[aria-label='Point at something for the message']")
        ?.click(),
    )
    await act(settle)
    for (const key of ["ArrowDown", "Enter"])
      await act(async () =>
        document
          .querySelector("[data-pointing]")
          ?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true })),
      )
  }
  const quotes = () => selectComposerQuotes(store.getState(), "a")
  const told = () => document.querySelector(".phone-trouble")?.textContent
  await point()
  expect(quotes().map(({ quote, comment }) => [quote.split("\n")[0], comment])).toEqual([
    ["“Low Tide” heading on the iPhone 17 simulator", ""],
  ])
  expect(told()).toBe("Added to your message")
  for (let more = 0; more < 8; more += 1) await point()
  expect(quotes()).toHaveLength(8)
  expect(told()).toBe("The message has no room for it")
})

const icon = () => document.querySelector<HTMLElement>("[data-agent-may]")
const choices = async () => {
  await act(async () =>
    icon()?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  return [...document.querySelectorAll<HTMLElement>("[role=menuitemradio]")]
}
const choose = async (at: number) => {
  const choice = (await choices())[at]
  await act(async () => choice?.click())
  await act(settle)
}

it("[SIMVIEW-010|test|named] starts at use, and names what the agent may do", async () => {
  await open([iphone])
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can use it")
  const offered = await choices()
  expect(offered.map((each) => each.textContent)).toEqual([
    "Can use itTaps, types and looks",
    "Can lookSees the screen, touches nothing",
    "Can’t use itOnly you see and touch it",
  ])
  expect(offered.map((each) => each.getAttribute("aria-checked"))).toEqual([
    "true",
    "false",
    "false",
  ])
})

it("[SIMVIEW-010|test|chosen] puts the same phone there again with what was chosen", async () => {
  const fake = await open([iphone])
  await choose(1)
  expect(fake.calls).toContainEqual([
    "setCompanion",
    "a",
    { ...iphone, lends: "reading" },
    "person",
  ])
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can look")
  await choose(2)
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can’t use it")
})

it("[SIMVIEW-010|test|not-saved] says so and keeps showing what holds", async () => {
  const fake = await open([{ ...iphone, lends: "nothing" }])
  fake.refuse("setCompanion", "unavailable")
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  await choose(0)
  expect(document.querySelector("[role=alert]")?.textContent).toBe(
    "Couldn’t change it. Try again.",
  )
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can’t use it")
  warned.mockRestore()
})

it("[SIMVIEW-010|test|only-beside] is not there while no phone stands beside the chat", async () => {
  await open([])
  expect(document.querySelector(".artifact-toolbar")).not.toBeNull()
  expect(icon()).toBeNull()
})

const pad = { ...companion, at: "pad", title: "iPad Pro 11-inch" }
const pick = async (name: string) => {
  const menu = document.querySelector<HTMLElement>(".phone-menu-button")
  await act(async () =>
    menu?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  await act(settle)
  const items = [...document.querySelectorAll<HTMLElement>("[role^=menuitem]")]
  await act(async () => items.find((each) => each.textContent?.startsWith(name))?.click())
  await act(settle)
}

it("[SIMVIEW-010|test|phone-changed-meanwhile] another phone picked before the choice is saved keeps the choice", async () => {
  const fake = await open([iphone], true)
  const writes = heldWrites(fake)
  await choose(2)
  await pick("iPad")
  expect(writes.map((each) => each.companion)).toEqual([{ ...iphone, lends: "nothing" }])
  await writes[0]?.answer()
  await act(settle)
  expect(writes[1]?.companion).toEqual({ ...pad, lends: "nothing" })
  await writes[1]?.answer()
  await fake.stands([{ ...iphone, lends: "nothing" }], 1002)
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can’t use it")
  await fake.stands([{ ...pad, lends: "nothing" }], 1003)
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can’t use it")
  expect(writes).toHaveLength(2)
})

it("[SIMVIEW-010|test|chosen-while-placed] a choice made before another phone stands there is about that phone", async () => {
  const fake = await open([iphone], true)
  const writes = heldWrites(fake)
  await pick("iPad")
  await choose(2)
  await writes[0]?.answer()
  await act(settle)
  expect(writes.map((each) => each.companion)).toEqual([
    { ...pad, lends: "everything" },
    { ...pad, lends: "nothing" },
  ])
})

it("[SIMVIEW-010|test|changed-elsewhere] shows what another window chose once its own is saved", async () => {
  const fake = await open([iphone])
  const writes = heldWrites(fake)
  await choose(2)
  await writes[0]?.answer()
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can’t use it")
  await fake.stands([{ ...iphone, lends: "reading" }], 1002)
  expect(icon()?.getAttribute("aria-label")).toBe("Agent can look")
})

it("[SIMVIEW-010|test|removed-while-saving] is taken away after what was still being saved", async () => {
  const fake = await open([iphone])
  const writes = heldWrites(fake)
  await choose(2)
  const remove = document.querySelector<HTMLElement>("[aria-label='Remove from chat']")
  await act(async () => remove?.click())
  await act(settle)
  const removals = () => fake.calls.filter(([call]) => call === "removeCompanion")
  expect(removals()).toHaveLength(0)
  await writes[0]?.answer()
  await act(settle)
  expect(removals()).toHaveLength(1)
})

it("[SIMVIEW-012|test|tap] shows where the chat's agent tapped once its companion says so", async () => {
  const fake = await open([iphone])
  const sent = [
    { name: "x", value: 2_000 },
    { name: "y", value: 4_000 },
  ]
  await fake.stands([{ ...iphone, lastUse: { number: 1, tool: "tap", sent } }], 1_002)
  const arrow = document.querySelector<HTMLElement>("[data-agent-arrow]")
  expect(arrow?.style.transform).toBe("translate(20%, 40%)")
})
