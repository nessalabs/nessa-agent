// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { samplePhones, sampleSimulators } from "../../../simulators/testing"
import { SimulatorsContext } from "../../../simulators/ui/simulators-context"
import {
  closeView,
  followWorkspace,
  loadWorkspace,
  openSession,
  openView,
} from "../../adapters/store/commands"
import type { Companion } from "../../model/companion"
import { emptyTranscript } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { Conversation } from "../panes/conversation"

let root: Root
let roomNow = { width: 900, height: 700 }
const resized = new Set<() => void>()

beforeEach(async () => {
  await import("./corner-phone")
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  roomNow = { width: 900, height: 700 }
  class Observer {
    readonly tell: () => void
    constructor(told: (entries: readonly unknown[]) => void) {
      this.tell = () => told([{ contentRect: roomNow }])
    }
    observe() {
      resized.add(this.tell)
      this.tell()
    }
    unobserve() {}
    disconnect() {
      resized.delete(this.tell)
    }
  }
  vi.stubGlobal("ResizeObserver", Observer)
  vi.stubGlobal("IntersectionObserver", Observer)
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((media: string) => ({
    matches: false,
    media,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  root = createRoot(document.body.appendChild(document.createElement("div")))
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  resized.clear()
  vi.unstubAllGlobals()
})

const quiet = () => new Promise<void>((done) => setTimeout(done, 60))
const appears = async () => {
  for (let looks = 0; looks < 60 && !corner()?.hasAttribute("data-shown"); looks += 1)
    await act(quiet)
  expect(corner()?.hasAttribute("data-shown")).toBe(true)
}

const simulator = { appId: null, view: "simulator" }
const iphone: Companion = { ...simulator, at: "17", title: "iPhone 17" }

const standing = { width: 603, height: 1_311 }

async function open({ isOn = true, missing = false, shows = standing } = {}) {
  const mac = {
    phones: samplePhones.map((each) => ({
      ...each,
      power: isOn ? ("on" as const) : ("off" as const),
    })),
    ...(missing ? { missing: "helper" as const } : {}),
  }
  const source = sampleSimulators({ after: (_, run) => run(), mac })
  const watched: string[] = []
  const closed: string[] = []
  const watch = source.watch
  let end: ((why: "lost" | "denied") => void) | undefined
  let list = source.list
  const here = {
    source: {
      ...source,
      list: () => list(),
      watch: ((phoneId, reader) => {
        watched.push(phoneId)
        end = reader.ended
        const picture = watch(phoneId, reader)
        void reader.draw({ kind: "still", bytes: new Uint8Array(1) })
        return {
          close: () => {
            closed.push(phoneId)
            picture.close()
          },
        }
      }) as typeof watch,
    },
    draw: ((_, { onSize }) => ({
      draw: async () => onSize(shows),
      photo: async () => undefined,
      film: () => undefined,
      close: () => {},
    })) as NonNullable<React.ContextType<typeof SimulatorsContext>>["draw"],
  }
  const fake = fakeSource()
  const store = testStore(fake)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  let revision = 1_001
  const stands = async (sessionId: string, companions: readonly Companion[]) => {
    store.dispatch(openSession({ sessionId }))
    await settle()
    const transcript = {
      ...emptyTranscript(sessionId),
      companions,
      revision: (revision += 1),
    }
    fake.emit({ kind: "transcript", transcript })
    await settle()
  }
  await stands("a", [iphone])
  const show = (sessionId: string) =>
    act(async () => {
      root.render(
        <Provider store={store}>
          <ClockProvider now={() => 0} elapsed={() => performance.now()}>
            <SimulatorsContext value={here}>
              <Conversation
                key={sessionId}
                sessionId={sessionId}
                onHeadingVisible={() => {}}
              />
            </SimulatorsContext>
          </ClockProvider>
        </Provider>,
      )
      await quiet()
    })
  await show("a")
  return {
    store,
    watched,
    closed,
    show,
    stands: (sessionId: string, companions: readonly Companion[]) =>
      act(() => stands(sessionId, companions)),
    lists: (next: typeof list) => {
      list = next
    },
    end: (why: "lost" | "denied") => act(async () => end?.(why)),
    view: () => store.getState().workspace.chatDetails.view,
    resize: (next: typeof roomNow) =>
      act(async () => {
        roomNow = next
        for (const tell of resized) tell()
        await quiet()
      }),
  }
}

const corner = () => document.querySelector<HTMLElement>(".corner-view")
const press = (label: string) =>
  act(async () => {
    corner()?.querySelector<HTMLElement>(`[aria-label="${label}"]`)?.click()
    await quiet()
  })

it("[SIMVIEW-019|test|own-shape] lies on its side with a picture that already does", async () => {
  await open({ shows: { width: 1_311, height: 603 } })
  await appears()
  const box = document.querySelector<HTMLElement>(".small-phone")?.style
  const long = (name: string) => parseFloat(box?.getPropertyValue(name) ?? "")
  expect(long("--small-high")).toBeCloseTo(136, 0)
  expect(long("--small-wide")).toBeGreaterThan(270)
  expect(long("--phone-lying")).toBe(0)
})

it("[SIMVIEW-019|test|shown] shows the phone beside the chat live, and takes no touch itself", async () => {
  const { watched } = await open()
  await appears()
  expect(corner()?.textContent).toContain("iPhone 17")
  expect(watched).toEqual(["17"])
  const phone = corner()?.querySelector('[role="application"]')
  expect(phone?.closest("[inert]")).not.toBeNull()
})

it("[SIMVIEW-019|test|only-while-on] is not there for a phone that is off or not ready yet, nor without one", async () => {
  const off = await open({ isOn: false })
  expect(corner()).toBeNull()
  expect(off.watched).toEqual([])
  await act(async () => root.render(null))
  await open({ missing: true })
  expect(corner()).toBeNull()
  await act(async () => root.render(null))
  const on = await open()
  await appears()
  await on.stands("a", [])
  expect(corner()).toBeNull()
  expect(on.closed).toEqual(["17"])
})

it("[SIMVIEW-020|test|opens] opens the big view from the picture and from its frame, and is away while a big view is open", async () => {
  const { store, view, watched, closed } = await open()
  await appears()
  await press("Open iPhone 17 beside the chat")
  expect(view()).toMatchObject({ kind: "companion", companion: simulator })
  expect(corner()).toBeNull()
  expect(closed).toEqual(["17"])
  await act(async () => {
    store.dispatch(closeView())
    await quiet()
  })
  await appears()
  expect(watched).toEqual(["17", "17"])
  await press("Open beside the chat")
  expect(view()).toMatchObject({ kind: "companion" })
})

it("[SIMVIEW-020|test|hidden] stays hidden in that chat, also after another one, until its big view was opened", async () => {
  const { store, show, stands, closed } = await open()
  await appears()
  await press("Hide")
  expect(corner()).toBeNull()
  expect(closed).toEqual(["17"])
  expect(document.activeElement?.getAttribute("data-companion")).toBe("/simulator")
  await stands("b", [iphone])
  await show("b")
  await appears()
  await show("a")
  expect(corner()).toBeNull()
  await act(async () => {
    store.dispatch(openView({ kind: "companion", sessionId: "a", companion: simulator }))
    store.dispatch(closeView())
    await quiet()
  })
  await appears()
})

it("[SIMVIEW-019|test|gone] goes when the picture may not be seen", async () => {
  const { end } = await open()
  await appears()
  await end("denied")
  expect(corner()).toBeNull()
})

it("[SIMVIEW-019|test|gone] stays gone when an older list still says the phone is on", async () => {
  const { lists, end, watched } = await open()
  await appears()
  const on = {
    ok: true as const,
    value: { phones: samplePhones.map((each) => ({ ...each, power: "on" as const })) },
  }
  let answerLate = () => {}
  lists(() => new Promise((done) => (answerLate = () => done(on))))
  await act(async () => {
    window.dispatchEvent(new Event("focus"))
    await quiet()
  })
  lists(async () => ({
    ok: true,
    value: { phones: on.value.phones.map((each) => ({ ...each, power: "off" })) },
  }))
  await end("lost")
  await act(quiet)
  await act(async () => {
    answerLate()
    await quiet()
  })
  expect(corner()).toBeNull()
  expect(watched).toEqual(["17"])
})

it("[SIMVIEW-019|test|never-in-the-way] leaves room for it at the end of the chat, and scrolls the chat", async () => {
  await open()
  await appears()
  const foot = () => document.querySelector<HTMLElement>(".workspace-transcript-foot")
  expect(Number.parseInt(foot()?.style.height ?? "", 10)).toBeGreaterThan(280)
  const scroller = document.querySelector<HTMLElement>(".workspace-transcript")
  if (!scroller) throw new Error("no chat")
  const before = scroller.scrollTop
  const wheel = new WheelEvent("wheel", { deltaY: 40, bubbles: true })
  await act(async () => corner()?.dispatchEvent(wheel))
  expect(scroller.scrollTop).toBe(before + 40)
  await press("Hide")
  expect(foot()).toBeNull()
})

it("[SIMVIEW-019|test|room] closes the picture where the chat has no room for it", async () => {
  const { resize, closed } = await open()
  await appears()
  await resize({ width: 500, height: 700 })
  expect(corner()).toBeNull()
  expect(closed).toEqual(["17"])
  await resize({ width: 900, height: 500 })
  expect(corner()).toBeNull()
  await resize({ width: 900, height: 700 })
  await appears()
})
