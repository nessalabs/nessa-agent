// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { createLivePage, type LivePage } from "../application/live-page"
import type { AgentView } from "../model/agent-view"
import { AgentViewCard } from "./agent-view"
import { AgentPagesProvider, type PageFrame } from "./page-card"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const pageView = (title: string, more: Partial<AgentView> = {}): AgentView => ({
  viewId: title,
  version: "1.0",
  state: "open",
  kind: "page",
  page: {
    artifactId: "art-1",
    title,
    height: "medium",
    file: { name: "page.html", version: 1, digest: title.repeat(8), size: 40 },
  },
  actions: [{ id: "done", label: "Done", answer: "I am done." }],
  fallback: "A page is ready.",
  ...more,
})

const Frame: PageFrame = ({ html, title, onLeft }) => (
  <button data-frame={title} onClick={() => onLeft("took-keys")}>
    {html}
  </button>
)

let host: HTMLDivElement
let root: Root
const read = vi.fn((_page: unknown, file: { digest: string }) =>
  Promise.resolve(new Blob([`<p>${file.digest}</p>`])),
)
beforeEach(() => {
  read.mockClear()
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const show = (live: LivePage | undefined, ...views: AgentView[]) =>
  act(async () => {
    root.render(
      <StrictMode>
        <AgentPagesProvider value={live && { live, Frame, read }}>
          {views.map((view) => (
            <AgentViewCard
              key={view.viewId}
              view={view}
              sessionId="chat-1"
              pressing={undefined}
              disabled={false}
              opensPage={view === views.at(-1)}
              onPress={vi.fn()}
              onTimer={vi.fn()}
            />
          ))}
        </AgentPagesProvider>
      </StrictMode>,
    )
    await new Promise((resolve) => setTimeout(resolve, 5))
  })
const frames = () =>
  [...host.querySelectorAll("[data-frame]")].map((each) =>
    each.getAttribute("data-frame"),
  )
const card = (title: string) => host.querySelector(`[data-view="${title}"]`)
const press = (title: string, name: string) =>
  act(async () => {
    const buttons = [...(card(title)?.querySelectorAll("button") ?? [])]
    buttons.find((each) => each.textContent === name)?.click()
    await new Promise((resolve) => setTimeout(resolve, 5))
  })

it("says who made the page and draws its bytes in a frame of its own (CHATVIEW-020)", async () => {
  await show(createLivePage(), pageView("Tempo"))
  expect(card("Tempo")?.querySelector("header")?.textContent).toContain(
    "Made by the agent",
  )
  expect(frames()).toEqual(["Tempo"])
  expect(host.querySelector("[data-frame]")?.textContent).toBe(
    `<p>${"Tempo".repeat(8)}</p>`,
  )
  expect(card("Tempo")?.querySelector("footer")?.textContent).toBe("Done")
})

it("keeps one page live, opens another on request, and makes an ended one small (CHATVIEW-022)", async () => {
  const live = createLivePage()
  const first = pageView("First")
  const second = pageView("Second")
  await show(live, first, second)
  expect(frames()).toEqual(["Second"])
  await press("First", "Open")
  expect(frames()).toEqual(["First"])
  await show(live, { ...first, state: "ended" }, second)
  expect(frames()).toEqual([])
  expect(card("First")?.querySelector("button")).toBeNull()
  expect(card("First")?.textContent).toContain("Made by the agent")
  await press("Second", "Open")
  expect(frames()).toEqual(["Second"])
})

it("opens again after its card left the screen and came back (CHATVIEW-022)", async () => {
  const live = createLivePage()
  await show(live, pageView("Tempo"))
  await show(live)
  await show(live, pageView("Tempo"))
  expect(frames()).toEqual(["Tempo"])
})

it("offers Try again for a page that stopped, and draws nothing until then (PANELWATCH-003)", async () => {
  const view = pageView("Tempo")
  const live = createLivePage(undefined, [`${view.viewId}:${view.page?.file?.digest}`])
  await show(live, view)
  expect(frames()).toEqual([])
  expect(card("Tempo")?.textContent).toContain("This page stopped responding")
  await press("Tempo", "Try again")
  expect(frames()).toEqual(["Tempo"])
})

it("says so when the page cannot be read, and can be tried again (CHATVIEW-020)", async () => {
  read.mockRejectedValueOnce(new Error("away"))
  await show(createLivePage(), pageView("Tempo"))
  expect(frames()).toEqual([])
  expect(card("Tempo")?.textContent).toContain("This page could not open")
  await press("Tempo", "Try again")
  expect(frames()).toEqual(["Tempo"])
})

it("still names the page and says that it could not open where pages cannot be drawn (CHATVIEW-021)", async () => {
  await show(undefined, pageView("Tempo"))
  expect(frames()).toEqual([])
  expect(card("Tempo")?.textContent).toBe("TempoThis page could not open")
})

it("rests as a small card with the page's name and Open, and gives the opened card the keyboard (CHATVIEW-022)", async () => {
  await show(createLivePage(), pageView("First"), pageView("Second"))
  expect(card("First")?.getAttribute("data-slot")).toBe("mini-view-note")
  expect(card("First")?.textContent).toBe("FirstMade by the agentOpen")
  expect(document.activeElement).toBe(document.body)
  await press("First", "Open")
  expect(document.activeElement).toBe(card("First"))
})

it("says which button was chosen once answered (CHATVIEW-022)", async () => {
  const answered = pageView("Tempo", { state: "answered", pressed: "done" })
  await show(createLivePage(), answered)
  expect(card("Tempo")?.textContent).toBe("TempoYou chose Done")
})

it("draws the new bytes once the agent changes the page, also after one that failed (CHATVIEW-020)", async () => {
  const live = createLivePage()
  const changed = (digest: string): AgentView => {
    const view = pageView("Tempo")
    const file = { name: "page.html", version: 2, digest, size: 40 }
    return {
      ...view,
      page: { artifactId: "art-1", title: "Tempo", height: "medium", file },
    }
  }
  await show(live, changed("one"))
  await show(live, changed("two"))
  expect(host.querySelector("[data-frame]")?.textContent).toBe("<p>two</p>")
  read.mockRejectedValueOnce(new Error("away"))
  await show(live, changed("three"))
  expect(card("Tempo")?.textContent).toContain("This page could not open")
  await show(live, changed("four"))
  expect(host.querySelector("[data-frame]")?.textContent).toBe("<p>four</p>")
})

it("leaves room for the next page when a card is answered while its page opens (CHATVIEW-022)", async () => {
  const answers: ((answer: "drawn") => void)[] = []
  const gone = vi.fn()
  const live = createLivePage({
    draw: () => new Promise((resolve) => answers.push(resolve)),
    gone,
    tryAgain: vi.fn(),
  })
  const first = pageView("First")
  await show(live, first)
  await show(live, { ...first, state: "answered", pressed: "done" })
  await act(async () => answers[0]?.("drawn"))
  expect(gone).toHaveBeenCalledWith(1)
  await show(live, { ...first, state: "ended" }, pageView("Second"))
  await act(async () => answers[1]?.("drawn"))
  await show(live, { ...first, state: "ended" }, pageView("Second"))
  expect(frames()).toEqual(["Second"])
})

it("opens only the newest page by itself, also when an older card appears later (CHATVIEW-022)", async () => {
  const live = createLivePage()
  const second = pageView("Second")
  await show(live, second)
  await show(live, pageView("First"), second)
  expect(frames()).toEqual(["Second"])
})

it("closes a page that keeps taking the keyboard, says why, and opens it again on request (CHATVIEW-021)", async () => {
  const live = createLivePage()
  await show(live, pageView("Tempo"))
  await act(async () => host.querySelector<HTMLElement>("[data-frame]")?.click())
  expect(frames()).toEqual([])
  expect(card("Tempo")?.textContent).toContain(
    "Closed because it kept taking the keyboard",
  )
  await press("Tempo", "Open")
  expect(frames()).toEqual(["Tempo"])
  expect(card("Tempo")?.textContent).not.toContain("Closed because")
  await show(live, pageView("Tempo"), pageView("Next"))
  expect(frames()).toEqual(["Next"])
  expect(card("Tempo")?.textContent).toBe("TempoMade by the agentOpen")
})
