// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  sampleAnswer,
  sampleRequestList,
  sampleRequests,
} from "../adapters/sample-requests"
import { foundRequests } from "../application/found-requests"
import type { PortsOf, RequestsSource } from "../application/ports"
import type { SendRefusal } from "../model/request"
import type { Turn } from "../../ui/use-chat-look"
import { RequestsView } from "./requests-view"
import { useRequestsPage } from "./use-requests-page"

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

type Shown = { source: RequestsSource; ports?: PortsOf; turn?: Turn; at?: string }

function Page({ source, ports, turn = 1, at }: Shown) {
  const [found] = useState(() => foundRequests(source, ports))
  const { page, did } = useRequestsPage({
    source: found,
    sessionId: "chat",
    project: "project",
    turn,
    servicesAt: at,
  })
  return <RequestsView page={page} did={did} />
}

const show = (shown: Shown) => act(async () => root.render(<Page {...shown} />))
const says = (words: string) =>
  vi.waitFor(() => expect(place.textContent).toContain(words))
const again = async () => {
  await act(async () => root.unmount())
  root = createRoot(place)
}
const all = sampleRequests()
const but = (change: Partial<RequestsSource>): RequestsSource => ({ ...all, ...change })
const named = (words: string) => {
  const found = [...place.querySelectorAll<HTMLElement>("button")].find((each) =>
    (each.getAttribute("aria-label") ?? each.textContent)?.includes(words),
  )
  if (!found) throw new Error(`no button ${words}`)
  return found
}
const press = (words: string) => act(async () => named(words).click())
const field = (label: string) => {
  const found = place.querySelector<HTMLInputElement | HTMLTextAreaElement>(
    `:is(input, textarea)[aria-label="${label}"]`,
  )
  if (!found) throw new Error(`no field ${label}`)
  return found
}
const type = (label: string, value: string) =>
  act(async () => {
    const at = field(label)
    const proto = Object.getPrototypeOf(at) as object
    Object.getOwnPropertyDescriptor(proto, "value")?.set?.call(at, value)
    at.dispatchEvent(new Event("input", { bubbles: true }))
  })
const send = () =>
  act(async () => place.querySelector<HTMLElement>(".requests-send")?.click())
const only = (...names: readonly string[]) =>
  sampleRequests(
    sampleRequestList.filter(({ listed }) => names.includes(listed.name ?? "")),
  )
const never = () => new Promise<never>(() => {})

it("[APITEST-009|test|each-state] says what it looks for, or why it shows nothing", async () => {
  const states: readonly (readonly [RequestsSource, string])[] = [
    [but({ find: never }), "Looking"],
    [sampleRequests([]), "No requests yet"],
    [
      but({ find: async () => ({ ok: false, why: "not_allowed" }) }),
      "You need permission to use terminals",
    ],
    [but({ read: never }), "Looking"],
    [but({ read: async () => ({ ok: false, why: "too_large" }) }), "too large to show"],
    [but({ read: async () => ({ ok: false, why: "busy" }) }), "Try again"],
    [all, "Sends GET to localhost:3000/api/orders?limit=3"],
    [only("Replace a product"), "Type a value for {{token}} first."],
    [only("Live prices"), "It is on another computer."],
  ]
  for (const [source, words] of states) {
    await show({ source })
    await says(words)
    await again()
  }
})

it("[APITEST-009|test|each-state] shows each kind of answer with its word and color", async () => {
  for (const [status, words, kind] of [
    [201, "201 Created", "good"],
    [302, "302 Found", "moved"],
    [404, "404 Not Found", "wrong"],
    [503, "503 Service Unavailable", "failed"],
  ] as const) {
    const value = sampleAnswer(status, "pong", { milliseconds: 1420 })
    await show({ source: but({ send: async () => ({ ok: true, value }) }) })
    await says("Newest orders")
    await send()
    await says(words)
    await says("1.4 s4 B")
    await says("pong")
    expect(place.querySelector("[data-kind]")?.getAttribute("data-kind")).toBe(kind)
    await again()
  }
})

it("[APITEST-007|test|refusals] says why no answer came, and [APITEST-007|test|may-have-arrived] whether the request may have arrived", async () => {
  const states: readonly (readonly [SendRefusal, boolean, string, string])[] = [
    ["nothing_there", false, "Nothing answers on port 3000", "Start the project"],
    ["nothing_there", true, "It broke off", "may have arrived"],
    ["too_late", true, "It took too long", "may have arrived"],
    ["too_late", false, "It took too long", "Nothing was sent"],
    ["nessas_own_port", false, "Nessa itself uses port 3000", "port of your project"],
    ["unanswered", true, "Nessa didn’t get an answer", "may have arrived"],
  ]
  for (const [why, mayHaveArrived, title, words] of states) {
    const refused = { ok: false, why: { why, mayHaveArrived } } as const
    await show({ source: but({ send: async () => refused }) })
    await says("Newest orders")
    await send()
    await says(title)
    await says(words)
    await again()
  }
})

it("[APITEST-005|test|sent-as-shown] sends the changed request once, and nothing while it can't", async () => {
  const sends = vi.fn<RequestsSource["send"]>(never)
  await show({ source: but({ send: sends }) })
  await says("Newest orders")
  await type("Address", "localhost:3000/api/{{id}}")
  await says("Type a value for {{id}} first.")
  await send()
  expect(sends).not.toHaveBeenCalled()
  await type("Address", "localhost:3000/api/7")
  await says("Sends GET to localhost:3000/api/7")
  await send()
  await send()
  expect(sends).toHaveBeenCalledExactlyOnceWith(
    "chat",
    "project",
    expect.objectContaining({ method: "GET", port: 3000, path: "/api/7" }),
  )
  await says("Waiting for the answer")
})

it("[APITEST-009|test|each-state] keeps a draft and an answer with its request", async () => {
  await show({ source: all })
  await says("Newest orders")
  await send()
  await says("200 OK")
  await type("Headers", "Accept: text/csv")
  await says("The request has changed since this answer.")
  await press("Place an order")
  await vi.waitFor(() => expect(field("Body").value).toContain("product_id"))
  expect(place.textContent).not.toContain("200 OK")
  await press("Newest orders")
  await says("200 OK")
  expect(field("Headers").value).toBe("Accept: text/csv")
})

it("[APITEST-009|test|each-state] keeps the text when the file changes, until the person takes the file’s", async () => {
  let mark = "1"
  const source: RequestsSource = {
    ...all,
    find: async (chat) => {
      const found = await all.find(chat)
      if (!found.ok) return found
      const requests = found.value.requests.map((each) => ({ ...each, mark }))
      return { ok: true, value: { ...found.value, requests } }
    },
    read: async () => ({
      ok: true,
      value: {
        text: { method: "GET", address: `:${mark}`, headers: "", body: "" },
        mark,
      },
    }),
  }
  await show({ source, turn: "working" })
  await vi.waitFor(() => expect(field("Address").value).toBe(":1"))
  mark = "2"
  await show({ source, turn: 2 })
  await says("The file has changed.")
  expect(field("Address").value).toBe(":1")
  await press("Use the file’s")
  await vi.waitFor(() => expect(field("Address").value).toBe(":2"))
  expect(place.textContent).not.toContain("The file has changed.")
})

it("[APITEST-009|test|by-keyboard] sends from any field, and a field lets go before the page closes", async () => {
  const sends = vi.fn(all.send)
  await show({ source: but({ send: sends }) })
  await says("Newest orders")
  field("Headers").focus()
  const key = (init: KeyboardEventInit) =>
    act(async () => {
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { bubbles: true, ...init }),
      )
    })
  await key({ key: "Enter" })
  expect(sends).not.toHaveBeenCalled()
  await key({ key: "Enter", ctrlKey: true })
  await says("200 OK")
  expect(sends).toHaveBeenCalledTimes(1)
  expect(field("Headers").closest("[data-escape-cancels]")).not.toBeNull()
  await key({ key: "Escape" })
  expect(document.activeElement).toBe(document.body)
  for (const each of place.querySelectorAll(".requests-list button"))
    expect((each as HTMLElement).tabIndex).toBe(0)
})

it("[APITEST-009|test|made-during-the-chat] looks again when the agent’s turn ends", async () => {
  let source = sampleRequests([])
  const now = but({
    find: (chat) => source.find(chat),
  })
  await show({ source: now, turn: "working" })
  await says("No requests yet")
  source = all
  await show({ source: now, turn: 2 })
  await says("Newest orders")
})

it("[APITEST-009|test|made-in-a-turn-not-seen] looks again after a turn the window only saw the end of", async () => {
  let source = sampleRequests([])
  const now = but({ find: (chat) => source.find(chat) })
  await show({ source: now, turn: 1 })
  await says("No requests yet")
  source = all
  await show({ source: now, turn: 2 })
  await says("Newest orders")
})

it("[APITEST-009|test|service-that-answers] starts a request to a service that begins to answer", async () => {
  let ports: readonly number[] = []
  const shown = { source: sampleRequests([]), ports: async () => ports }
  await show({ ...shown, at: "1" })
  await says("No requests yet")
  ports = [4000]
  await show({ ...shown, at: "2" })
  await vi.waitFor(() => expect(field("Address").value).toBe("http://localhost:4000/"))
})
