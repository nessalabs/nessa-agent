// @vitest-environment jsdom
import { act, createRef, useState, type ComponentProps, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import type { AgentView, Conversation } from "../model"
import { OpenCards } from "./open-cards"

vi.mock("@nessa-ui/react/composer-queue", () => ({
  ComposerQueue: ({ children }: { children: ReactNode }) => <ol>{children}</ol>,
  ComposerQueueItem: ({ children }: { children: ReactNode }) => <li>{children}</li>,
}))

type Entry = Pick<
  IntersectionObserverEntry,
  "target" | "intersectionRect" | "boundingClientRect"
>

let tell: (entries: Entry[]) => void
let observed: Set<Element>

class FakeSight {
  constructor(told: (entries: Entry[]) => void) {
    tell = told
    observed = new Set()
  }
  observe(card: Element) {
    observed.add(card)
  }
  unobserve(card: Element) {
    observed.delete(card)
  }
  disconnect() {}
}

const store = {
  dispatch: vi.fn(() => Promise.resolve()),
  getState: () => ({}),
  subscribe: () => () => {},
  replaceReducer: vi.fn(),
}

const message = (viewId: string, more: Partial<AgentView> = {}): AgentView => ({
  viewId,
  version: "1.0",
  state: "open",
  kind: "message",
  message: { to: viewId, text: "On my way" },
  actions: [{ id: "send", label: "Send", answer: "Send it." }],
  fallback: "",
  ...more,
})

const rang = (viewId: string): AgentView => ({
  ...message(viewId),
  kind: "timer",
  timer: { label: viewId, seconds: 60 },
  clock: {
    state: "finished",
    revision: 1,
    lengthMs: 60_000,
    endsAtMs: 0,
    openUntilMs: 9_000_000,
  },
})

const conversation = (views: AgentView[], queued: string[] = []) =>
  ({
    id: "tab",
    turns: [{ id: "a", from: "assistant", turnId: "a", text: "", views }],
    remote: {
      queueComplete: true,
      pending: queued.map((text) => ({
        turnId: text,
        text,
        attachments: [],
        mode: "queued",
      })),
    },
  }) as unknown as Conversation

let host: HTMLDivElement
let root: Root
const onReturnFocus = vi.fn()
const chat = createRef<HTMLDivElement>()

function Hiding(props: Omit<ComponentProps<typeof OpenCards>, "hidden" | "onHide">) {
  const [hidden, setHidden] = useState<readonly string[]>([])
  return (
    <OpenCards
      {...props}
      hidden={hidden}
      onHide={(mark) => setHidden((marks) => [...marks, mark])}
    />
  )
}

const show = (views: AgentView[], queued?: string[]) =>
  act(async () =>
    root.render(
      <Provider store={store as never}>
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <div ref={chat}>
            {views.map(({ viewId }) => (
              <i key={viewId} data-view={viewId} />
            ))}
          </div>
          <Hiding
            conversation={conversation(views, queued)}
            gatewayAvailable
            chat={chat}
            onReturnFocus={onReturnFocus}
          />
        </ClockProvider>
      </Provider>,
    ),
  )

const see = (part: number, ...ids: string[]) =>
  act(async () =>
    tell(
      [...observed]
        .filter((card) => ids.includes((card as HTMLElement).dataset["view"] ?? ""))
        .map((target) => ({
          target,
          boundingClientRect: { height: 100 } as DOMRectReadOnly,
          intersectionRect: { height: part * 100 } as DOMRectReadOnly,
        })),
    ),
  )

const pills = () =>
  [...host.querySelectorAll<HTMLElement>("[data-pill]")].map(({ textContent }) =>
    textContent?.trim(),
  )
const room = () => host.querySelector<HTMLElement>(".open-cards-room[data-open]")
const press = (target: Element | null | undefined) =>
  act(async () => (target as HTMLElement).click())
const cross = (name: string) => host.querySelector(`[aria-label="Hide ${name}"]`)
const pill = (at: number) => host.querySelectorAll("[data-pill]")[at]

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  vi.stubGlobal("IntersectionObserver", FakeSight)
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(400)
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

it("[CHATVIEW-029|test|only-out-of-view] a pill stands only for a card that is out of view", async () => {
  await show([message("Priya"), message("Sent", { state: "answered" })])
  expect(pills()).toEqual([])
  await see(1, "Priya", "Sent")
  expect(pills()).toEqual([])
  await see(0.4, "Priya")
  expect(pills()).toEqual([])
  await see(0, "Priya", "Sent")
  expect(pills()).toEqual(["PPriyaNot sent"])
})

it("[CHATVIEW-029|test|opens-the-card] a pill opens the card, which works as in the chat", async () => {
  await show([message("Priya")])
  await see(0, "Priya")
  await press(pill(0))
  const send = [...(room()?.querySelectorAll("button") ?? [])].find(
    ({ textContent }) => textContent === "Send",
  )
  await press(send)
  expect(store.dispatch).toHaveBeenCalledTimes(1)
})

it("[CHATVIEW-029|test|the-rest-behind-one-pill] one other card opens at once, more open a list", async () => {
  await show([message("Priya"), rang("Tea")])
  await see(0, "Priya", "Tea")
  expect(pills()).toEqual(["Time’s upTea", "+1"])
  await press(pill(1))
  expect(room()?.textContent).toContain("Priya")

  await show([message("Priya"), message("Sam"), rang("Tea")])
  await see(0, "Priya", "Sam", "Tea")
  await press(pill(1))
  expect(room()).toBeNull()
  await press(pill(1))
  const rows = [...(room()?.querySelectorAll("li button:first-child") ?? [])]
  expect(rows.map(({ textContent }) => textContent)).toEqual([
    "PPriyaNot sent",
    "SSamNot sent",
  ])
  await press(rows[1])
  expect(room()?.querySelector("[data-view]")?.getAttribute("data-view")).toBe("Sam")
})

it("[CHATVIEW-029|test|not-measured-yet] a new card in view never flashes a pill", async () => {
  await show([message("Priya")])
  await see(1, "Priya")
  await show([message("Priya"), message("Sam")])
  expect(pills()).toEqual([])
  await see(0, "Sam")
  expect(pills()).toEqual(["SSamNot sent"])
})

it("[CHATVIEW-029|test|closes] Escape gives focus back, and a press elsewhere or the card in view closes", async () => {
  await show([message("Priya")])
  await see(0, "Priya")
  await press(pill(0))
  const escape = new KeyboardEvent("keydown", { key: "Escape", cancelable: true })
  await act(async () => void document.dispatchEvent(escape))
  expect(room()).toBeNull()
  expect(escape.defaultPrevented).toBe(true)
  expect(document.activeElement).toBe(pill(0))

  await show([message("Priya"), message("Sam")])
  await see(0, "Priya", "Sam")
  await press(pill(1))
  await act(
    async () =>
      void document.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", isComposing: true }),
      ),
  )
  expect(room()).not.toBeNull()
  await act(
    async () =>
      void document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" })),
  )
  expect(document.activeElement).toBe(pill(1))
  await show([message("Priya")])

  await press(pill(0))
  await act(
    async () =>
      void document.body.dispatchEvent(new Event("pointerdown", { bubbles: true })),
  )
  expect(room()).toBeNull()

  await press(pill(0))
  await see(0.7, "Priya")
  expect(room()).toBeNull()
  expect(pills()).toEqual([])
})

it("[CHATVIEW-029|test|keys-do-not-animate] the room moves for a press and stands still for a key", async () => {
  await show([message("Priya")])
  await see(0, "Priya")
  const click = (detail: number) =>
    act(
      async () =>
        void pill(0)?.dispatchEvent(new MouseEvent("click", { bubbles: true, detail })),
    )
  await click(0)
  expect(room()?.dataset["still"]).toBe("true")
  await click(1)
  await click(1)
  expect(room()?.dataset["still"]).toBeUndefined()
})

it("[CHATVIEW-029|test|settled-card-leaves] a card that was sent shows that, then leaves", async () => {
  await show([message("Priya")])
  await see(0, "Priya")
  await press(pill(0))
  vi.useFakeTimers()
  room()?.querySelector("button")?.focus()
  await show([message("Priya", { state: "answered", pressed: "send" })])
  expect(pills()).toEqual([])
  expect(room()).not.toBeNull()
  await act(async () => vi.advanceTimersByTime(800))
  await show([message("Priya", { version: "1.1" })])
  expect(pills()).toEqual([])
  room()?.querySelector("button")?.focus()
  await act(async () => vi.advanceTimersByTime(1_000))
  expect(room()).toBeNull()
  expect(onReturnFocus).toHaveBeenCalled()
  await act(async () => vi.advanceTimersByTime(240))
  expect(host.querySelector(".open-cards [data-view]")).toBeNull()
})

it("[CHATVIEW-029|test|waiting-messages] messages that wait to be sent are one more behind the pill", async () => {
  await show([message("Priya")], ["Ship it", "Then rest"])
  await see(0, "Priya")
  expect(pills()).toEqual(["PPriyaNot sent", "+1"])
  await press(pill(1))
  expect(document.body.textContent).toContain("Ship it")
  await show([], ["Ship it"])
  expect(pills()).toEqual(["Queued1 message"])
})

it("[CHATVIEW-046|test|only-the-pill-goes] the cross hides the pill and presses nothing on the card", async () => {
  await show([message("Priya"), message("Sam")])
  await see(0, "Priya", "Sam")
  await press(pill(0))
  store.dispatch.mockClear()
  await press(cross("Priya"))
  expect(pills()).toEqual(["SSamNot sent"])
  expect(room()).toBeNull()
  expect(document.activeElement).toBe(pill(0))
  await press(cross("Sam"))
  expect(pills()).toEqual([])
  expect(onReturnFocus).toHaveBeenCalled()
  expect(store.dispatch).not.toHaveBeenCalled()

  await show([message("Priya", { version: "2.0" }), message("Sam")])
  expect(pills()).toEqual(["PPriyaNot sent"])
})

it("[CHATVIEW-046|test|one-of-the-rest] one behind the count is hidden from its list", async () => {
  await show([message("Priya"), message("Sam"), message("Mia")], ["Ship it"])
  await see(0, "Priya", "Sam", "Mia")
  await press(pill(1))
  expect(room()?.querySelectorAll("[aria-label^='Hide']")).toHaveLength(2)
  await press(room()?.querySelector("[aria-label='Hide Sam']"))
  expect(pills()).toEqual(["PPriyaNot sent", "+2"])
  expect(room()?.textContent).not.toContain("Sam")
  expect(room()?.textContent).toContain("Mia")
})

it("[PANELSEND-005|ui|own-notes-get-no-pill] shows no pill for Nessa's own note to the agent", async () => {
  await show([], [""])
  expect(pills()).toEqual([])
  await show([], ["", "Ship it"])
  expect(pills()).toEqual(["Queued1 message"])
})
