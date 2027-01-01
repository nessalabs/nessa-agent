// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ServicesSource } from "../application/ports"
import type { Service } from "../model/service"
import { sampleFoundServers, sampleServices, sampleServicesList } from "../testing"
import { ServicesView } from "./services-view"

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const show = (source: ServicesSource, at = "1", onQuote = vi.fn(), looks = false) =>
  act(async () =>
    root.render(
      <ServicesView
        source={source}
        sessionId="chat"
        at={at}
        looks={looks}
        onQuote={onQuote}
      />,
    ),
  )

const showFound = async (
  found: () => ReturnType<ServicesSource["find"]>,
  own: readonly Service[] = [],
) => {
  const find = vi.fn(found)
  const source = { ...sampleServices(own), find }
  await show(source, "1", vi.fn(), true)
  return { find, source }
}
const answers = async () => ({ ok: true, value: sampleFoundServers }) as const
const refuses = async () => ({ ok: false, why: "unanswered" }) as const
const foundRow = (port: number) =>
  place.querySelector<HTMLElement>(`[data-found="${port}"]`)

const row = (name: string) => place.querySelector<HTMLElement>(`[data-service="${name}"]`)
const named = (label: string) =>
  place.querySelector<HTMLElement>(`[aria-label="${label}"]`)
const press = (at: HTMLElement | null | undefined) => act(async () => at?.click())
const button = (words: string) =>
  [...place.querySelectorAll("button")].find((each) => each.textContent === words)

const [api, shop] = sampleServicesList as readonly [Service, Service, Service]

it("[SERVICES-010|test|opens-its-page] links to the page of what answers", async () => {
  await show(sampleServices())
  expect(row("Shop")?.querySelector("a")?.href).toBe("http://localhost:3000/")
  expect(row("Worker")?.querySelector("a")).toBeNull()
})

it("[SERVICES-010|test|stops] stops one, says so, and offers to start it again", async () => {
  await show(sampleServices())
  await press(named("Stop Shop"))
  expect(row("Shop")?.dataset.state).toBe("stopped")
  expect(row("Shop")?.textContent).toContain("Stopped")
  expect(place.textContent).toContain("2 running")
  await press(named("Start Shop"))
  expect(row("Shop")?.dataset.state).toBe("answering")
})

it("stops all, and starts all once nothing runs", async () => {
  await show(sampleServices())
  await press(button("Stop all"))
  expect(place.textContent).toContain("Nothing running")
  await press(button("Start all"))
  expect(place.textContent).toContain("3 running")
})

it("offers no Stop all for one", async () => {
  await show(sampleServices(sampleServicesList.slice(0, 1)))
  expect(button("Stop all")).toBeUndefined()
})

it("[SERVICES-010|test|shows-its-log] opens one log at a time and gives it to the chat", async () => {
  const onQuote = vi.fn()
  await show(sampleServices(undefined, "ready\n"), "1", onQuote)
  await press(row("Shop")?.querySelector<HTMLElement>(".service-open"))
  expect(row("Shop")?.querySelector("pre")?.textContent).toBe("ready")
  await press(button("Add to chat"))
  expect(onQuote).toHaveBeenCalledExactlyOnceWith("ready")
  await press(row("API")?.querySelector<HTMLElement>(".service-open"))
  expect(place.querySelectorAll("pre")).toHaveLength(1)
})

it("removes only what is over", async () => {
  const over: Service = { ...api, state: "ended" }
  await show(sampleServices([over, shop]))
  await press(row("Shop")?.querySelector<HTMLElement>(".service-open"))
  expect(named("Remove Shop")).toBeNull()
  await press(row("API")?.querySelector<HTMLElement>(".service-open"))
  await press(named("Remove API"))
  expect(row("API")).toBeNull()
})

it("says why an act was refused, and keeps the row", async () => {
  const source: ServicesSource = {
    ...sampleServices([{ ...shop, state: "stopped" }]),
    act: async () => ({ ok: false, why: "port_taken" }),
  }
  await show(source)
  await press(named("Start Shop"))
  expect(row("Shop")?.textContent).toContain("Port 3000 is already in use.")
})

it("reads the list again when what stands beside the chat changes", async () => {
  const list = vi.fn(sampleServices().list)
  const source = { ...sampleServices(), list }
  await show(source)
  await show(source)
  expect(list).toHaveBeenCalledTimes(1)
  await show(source, "2")
  expect(list).toHaveBeenCalledTimes(2)
})

it("[SERVICES-010|test|each-state] says that the list can't be read, and tries again", async () => {
  let isDown = true
  const well = sampleServices()
  await show({
    ...well,
    list: async (chat) => (isDown ? { ok: false, why: "unanswered" } : well.list(chat)),
  })
  expect(place.textContent).toContain("Can’t show the services")
  isDown = false
  await press(button("Try again"))
  expect(place.textContent).toContain("3 running")
})

it("[SERVICES-010|test|each-state] says that there are none", async () => {
  await show(sampleServices([]))
  expect(place.textContent).toContain("No services")
})

it("says when older lines are left out, and never shows an old run's log for a new one", async () => {
  let services: readonly Service[] = [shop]
  let isReadable = true
  const source: ServicesSource = {
    ...sampleServices(),
    list: async () => ({ ok: true, value: services }),
    log: async () =>
      isReadable
        ? { ok: true, value: { run: shop.run, text: "the old run", cut: true } }
        : { ok: false, why: "unanswered" },
  }
  await show(source)
  await press(row("Shop")?.querySelector<HTMLElement>(".service-open"))
  expect(place.querySelector("pre")?.textContent).toBe(
    "Older lines aren’t shown.\nthe old run",
  )
  isReadable = false
  services = [{ ...shop, run: shop.run + 1 }]
  await show(source, "2")
  expect(place.querySelector("pre")?.textContent).toBe("The log can’t be read right now.")
})

it("[SERVICES-010|test|reads-again] reads the list again by itself after no answer", async () => {
  vi.useFakeTimers()
  try {
    const source = sampleServices()
    let isAway = true
    const list = vi.fn((sessionId: string) =>
      isAway
        ? Promise.resolve({ ok: false, why: "unanswered" } as const)
        : source.list(sessionId),
    )
    await show({ ...source, list })
    expect(place.textContent).toContain("Can’t show the services")
    await act(async () => vi.advanceTimersByTimeAsync(3_000))
    expect(list).toHaveBeenCalledTimes(2)
    isAway = false
    await act(async () => vi.advanceTimersByTimeAsync(3_000))
    expect(row("Shop")).not.toBeNull()
    await act(async () => vi.advanceTimersByTimeAsync(30_000))
    expect(list).toHaveBeenCalledTimes(3)
  } finally {
    vi.useRealTimers()
  }
})

const fakeTime = async (run: () => Promise<void>) => {
  vi.useFakeTimers()
  try {
    await run()
  } finally {
    vi.useRealTimers()
  }
}
const pass = (ms: number) => act(async () => vi.advanceTimersByTimeAsync(ms))

it("[FOUNDSERVER-009|test|opens-its-page] shows each with its program and folder, and links to its page", async () => {
  await showFound(answers, sampleServicesList)
  expect(place.textContent).toContain("3 running")
  expect(foundRow(5173)?.textContent).toBe("nodeIn apps/admin5173")
  expect(foundRow(5173)?.querySelector("a")?.href).toBe("http://localhost:5173/")
  expect(foundRow(8025)?.textContent).toContain("In this chat’s folder")
  expect(foundRow(8025)?.querySelector("button")).toBeNull()
})

it("[FOUNDSERVER-009|test|not-on-localhost] has no link to one that localhost doesn't reach", async () => {
  const server = { port: 9000, program: "node", folder: "api", onLocalhost: false }
  await showFound(async () => ({ ok: true, value: { items: [server], hasMore: true } }))
  expect(foundRow(9000)?.textContent).toBe("nodeIn api, not on localhost9000")
  expect(foundRow(9000)?.querySelector("a")).toBeNull()
  expect(place.textContent).toContain("Only the first 1 are shown.")
})

it("[FOUNDSERVER-009|test|each-state] looks, says that there are none, and that it couldn't look", async () => {
  let answer: (told: Awaited<ReturnType<ServicesSource["find"]>>) => void = () => {}
  const { find } = await showFound(() => new Promise((told) => (answer = told)))
  expect(place.textContent).toBe("Looking")
  await act(async () => answer({ ok: false, why: "unanswered" }))
  expect(place.textContent).toContain("Nessa couldn’t look")
  await press(button("Try again"))
  expect(find).toHaveBeenCalledTimes(2)
  await act(async () => answer({ ok: true, value: { items: [], hasMore: false } }))
  expect(place.textContent).toContain("No services")
  expect(button("Try again")).toBeUndefined()
})

it("says nothing where Nessa can't look at all", async () => {
  await showFound(async () => ({ ok: false, why: "not_offered" }), sampleServicesList)
  expect(place.textContent).not.toContain("Other servers")
  expect(button("Try again")).toBeUndefined()
})

it("[FOUNDSERVER-009|test|own-services-go-on] shows the chat's own while it looks, and when it couldn't", async () => {
  await showFound(() => new Promise(() => {}), sampleServicesList)
  expect(row("Shop")).not.toBeNull()
  expect(place.textContent).not.toContain("Looking")
  await act(async () => root.render(null))
  await showFound(refuses, sampleServicesList)
  expect(row("Shop")?.dataset.state).toBe("answering")
  expect(place.textContent).toContain("Nessa couldn’t look")
})

it("[FOUNDSERVER-009|test|failed-look-keeps] keeps what it found when a look fails", () =>
  fakeTime(async () => {
    let isWell = true
    await showFound(() => (isWell ? answers() : refuses()))
    isWell = false
    await pass(5_000)
    expect(foundRow(5173)).not.toBeNull()
    expect(place.textContent).toContain("This may be out of date.")
    isWell = true
    await press(button("Try again"))
    expect(place.textContent).not.toContain("This may be out of date.")
  }))

it("[FOUNDSERVER-009|test|looks-again] looks again 5 seconds after it was answered", () =>
  fakeTime(async () => {
    let found = sampleFoundServers
    const { find } = await showFound(async () => {
      await new Promise((done) => setTimeout(done, 2_000))
      return { ok: true, value: found }
    })
    await pass(2_000)
    expect(foundRow(5173)).not.toBeNull()
    found = { items: [], hasMore: false }
    await pass(4_999)
    expect(find).toHaveBeenCalledTimes(1)
    await pass(2_001)
    expect(find).toHaveBeenCalledTimes(2)
    expect(foundRow(5173)).toBeNull()
  }))

it("[FOUNDSERVER-009|test|stops-looking] stops when it isn't on screen, and never looks where it may not", () =>
  fakeTime(async () => {
    const { find, source } = await showFound(answers)
    const shown = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden")
    document.dispatchEvent(new Event("visibilitychange"))
    await pass(60_000)
    expect(find).toHaveBeenCalledTimes(1)
    shown.mockRestore()
    await act(async () => document.dispatchEvent(new Event("visibilitychange")))
    expect(find).toHaveBeenCalledTimes(2)
    await act(async () => root.render(null))
    await pass(60_000)
    await show(source)
    await pass(60_000)
    expect(find).toHaveBeenCalledTimes(2)
    expect(place.textContent).toContain("No services")
  }))

it("looks at once for the next chat that the page is shown for", async () => {
  const { find, source } = await showFound(() => new Promise(() => {}))
  await act(async () =>
    root.render(
      <ServicesView source={source} sessionId="next" at="1" looks onQuote={vi.fn()} />,
    ),
  )
  expect(find.mock.calls).toEqual([["chat"], ["next"]])
})

it("[FOUNDSERVER-009|test|own-services-go-on] shows what was found when the chat's own can't be read", async () => {
  await show(
    {
      ...sampleServices(),
      find: answers,
      list: async () => ({ ok: false, why: "not_offered" }),
    },
    "1",
    vi.fn(),
    true,
  )
  expect(foundRow(5173)).not.toBeNull()
  expect(place.textContent).toContain("Services are off on this computer.")
  expect(button("Try again")).toBeDefined()
})
