// @vitest-environment jsdom
import { act, StrictMode, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  createKeptPages,
  type KeepAnswer,
  type KeptPage,
} from "../application/kept-pages"
import { createLivePage } from "../application/live-page"
import type { AgentView } from "../model/agent-view"
import { AgentViewCard } from "./agent-view"
import { KeptPageView } from "./kept-page"
import { AgentPagesProvider, type AgentPages, type PageFrame } from "./use-live-page"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const tempo: KeptPage = {
  artifactId: "tempo",
  version: 1,
  title: "Tempo",
  digest: "sha256:one",
  size: 40,
}
const card = (version = 1): AgentView => ({
  viewId: "view",
  version: "1.0",
  state: "open",
  kind: "page",
  page: {
    artifactId: "tempo",
    title: "Tempo",
    height: "medium",
    file: { name: "tempo.html", version, digest: "sha256:one", size: 40 },
  },
  actions: [{ id: "done", label: "Done", answer: "I am done." }],
  fallback: "A page is ready.",
})
const Frame: PageFrame = ({ html }) => <output>{html}</output>

let host: HTMLDivElement
let root: Root
let show: (pages: readonly KeptPage[]) => void
let answer: KeepAnswer
const add = vi.fn(async () => answer)
const remove = vi.fn(async () => answer)
const read = vi.fn(async (_page: unknown) => new Blob(["<p>tempo</p>"]))

const pagesWith = (live = createLivePage()): AgentPages => ({
  live,
  Frame,
  read,
  kept: createKeptPages({
    follow: (heard) => {
      show = heard
      return () => undefined
    },
    add,
    remove,
  }),
})

beforeEach(() => {
  answer = "done"
  vi.clearAllMocks()
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const settles = (what: () => void) =>
  act(async () => {
    what()
    await new Promise((resolve) => setTimeout(resolve, 5))
  })
const draw = (pages: AgentPages, what: ReactNode) =>
  settles(() =>
    root.render(
      <StrictMode>
        <AgentPagesProvider value={pages}>{what}</AgentPagesProvider>
      </StrictMode>,
    ),
  )
const drawCard = (pages: AgentPages, version?: number) =>
  draw(
    pages,
    <AgentViewCard
      view={card(version)}
      sessionId="chat"
      pressing={undefined}
      disabled={false}
      onPress={vi.fn()}
      onTimer={vi.fn()}
    />,
  )
const button = (name: string) =>
  [...host.querySelectorAll("button")].find((each) => each.textContent === name)

it("keeps the page a card shows, and offers it again once its dot is closed (CHATVIEW-028)", async () => {
  const pages = pagesWith()
  await drawCard(pages)
  await settles(() => button("Keep")?.click())
  expect(add).toHaveBeenCalledWith({ artifactId: "tempo", version: 1, title: "Tempo" })
  await settles(() => show([tempo]))
  expect(button("Kept")?.getAttribute("aria-disabled")).toBe("true")
  await settles(() => button("Kept")?.click())
  expect(add).toHaveBeenCalledTimes(1)
  await settles(() => show([]))
  expect(button("Keep")?.hasAttribute("aria-disabled")).toBe(false)
})

it("offers a newer card of a kept page, and says why a page is not kept (CHATVIEW-027)", async () => {
  const pages = pagesWith()
  await drawCard(pages, 2)
  await settles(() => show([tempo]))
  answer = "full"
  await settles(() => button("Keep")?.click())
  expect(add).toHaveBeenCalledWith({ artifactId: "tempo", version: 2, title: "Tempo" })
  expect(host.querySelector('header [role="alert"]')?.textContent).toBe(
    "No room. Close a kept page first",
  )
  answer = "failed"
  await settles(() => pages.kept?.drop("tempo"))
  expect(host.querySelector('header [role="alert"]')).toBeNull()
})

it("offers no Keep where no list is kept (CHATVIEW-028)", async () => {
  const { kept: _kept, ...pages } = pagesWith()
  await drawCard(pages)
  expect(host.querySelector("output")).not.toBeNull()
  expect(button("Keep")).toBeUndefined()
})

it("draws a kept page by itself, afresh each time, with no buttons for the agent (CHATVIEW-028)", async () => {
  const pages = pagesWith()
  await draw(pages, <KeptPageView page={tempo} />)
  expect(host.querySelector("output")?.textContent).toBe("<p>tempo</p>")
  expect(read.mock.calls[0]?.[0]).toEqual({ artifactId: "tempo" })
  expect(host.querySelectorAll("button")).toHaveLength(0)
  const first = host.querySelector("output")
  await draw(pages, null)
  expect(host.querySelector("output")).toBeNull()
  await draw(pages, <KeptPageView page={tempo} />)
  expect(host.querySelector("output")).not.toBeNull()
  expect(host.querySelector("output")).not.toBe(first)
})

it("does not open a page from its dot when it hung in its card, until it is asked to (CHATVIEW-028)", async () => {
  const tryAgain = vi.fn()
  const live = createLivePage(
    { draw: async () => "drawn", gone: () => undefined, tryAgain },
    ["tempo:sha256:one"],
  )
  const pages = pagesWith(live)
  await draw(pages, <KeptPageView page={tempo} />)
  expect(host.querySelector("output")).toBeNull()
  expect(host.textContent).toContain("This page stopped responding")
  await settles(() => button("Try again")?.click())
  expect(tryAgain).toHaveBeenCalledWith("tempo:sha256:one")
  expect(host.querySelector("output")).not.toBeNull()
  expect(document.activeElement?.getAttribute("aria-label")).toBe("Tempo")
})

it("says when closing the dot did not work (CHATVIEW-028)", async () => {
  const pages = pagesWith()
  await draw(pages, <KeptPageView page={tempo} />)
  answer = "failed"
  await settles(() => pages.kept?.drop("tempo"))
  expect(host.querySelector('[role="alert"]')?.textContent).toBe(
    "This page could not be closed. Try again",
  )
})

it("does not say a page could not be closed when a newer card was not kept (CHATVIEW-027)", async () => {
  const pages = pagesWith()
  await draw(pages, <KeptPageView page={tempo} />)
  answer = "failed"
  await settles(() => pages.kept?.keep({ ...tempo, version: 2 }))
  expect(host.querySelector('[role="alert"]')).toBeNull()
})
