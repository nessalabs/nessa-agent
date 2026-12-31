import { expect, it } from "vitest"
import type { Service, ServiceRefusal } from "./service"
import {
  actOnApp,
  isStillTrue,
  mayOpenOver,
  newsOf,
  noAnswer,
  notRunning,
  pressOf,
  troubleWords,
} from "./run-app"
import { newServiceList } from "./service-list"

const shop: Service = {
  serviceId: "shop",
  name: "Shop",
  command: "pnpm dev",
  port: 3000,
  run: 1,
  state: "stopped",
  leftOver: false,
  startedAtMs: 1,
}
const worker: Service = { ...shop, serviceId: "worker", port: undefined }
const pressed = { serviceId: "shop", after: 1, beside: null } as const

const list = (service: Service, why?: ServiceRefusal) => ({
  ...newServiceList,
  services: [service],
  ...(why ? { refused: { shop: { why, of: service } } } : {}),
})
const next = { ...shop, run: 2 }
const other = { ...shop, serviceId: "docs", port: 4000, startedAtMs: 2 }

it("[RUNAPP-001|unit|open-when-it-answers] opens the one that answers", () => {
  const up = { ...shop, state: "answering" } as const
  expect(pressOf([up, other, worker], notRunning)).toEqual({
    does: "open",
    page: "http://localhost:3000/",
  })
})

it("[RUNAPP-002|unit|started-from-the-list] knows what is being done to the app", () => {
  const up = { ...shop, state: "answering" } as const
  const stuck = { ...shop, state: "still_running" } as const
  for (const service of [shop, up, stuck])
    expect(actOnApp([service, worker], { shop: "stop" })).toBe("stop")
  expect(actOnApp([shop, other], { shop: "start" })).toBe("start")
  expect(actOnApp([up, other], { docs: "start" })).toBeNull()
  expect(actOnApp([shop, worker], { worker: "stop" })).toBeNull()
})

it("[RUNAPP-002|unit|the-last-one-started] goes by when each was started", () => {
  const up = { state: "answering" } as const
  for (const services of [
    [shop, other],
    [other, shop],
  ]) {
    expect(pressOf([...services, worker], notRunning)).toEqual({
      does: "start",
      service: other,
    })
    expect(
      pressOf(
        services.map((each) => ({ ...each, ...up })),
        notRunning,
      ),
    ).toEqual({ does: "open", page: "http://localhost:4000/" })
  }
})

it("[RUNAPP-002|unit|starts-and-opens] opens the newer run once it answers", () => {
  expect(newsOf(pressed, list({ ...next, state: "starting" })).is).toBe("waiting")
  expect(newsOf(pressed, list({ ...next, state: "running" })).is).toBe("waiting")
  expect(newsOf(pressed, list({ ...next, state: "answering" }))).toEqual({
    is: "open",
    page: "http://localhost:3000/",
  })
})

it("[RUNAPP-002|unit|waits-for-one-that-starts] starts no second one", () => {
  for (const state of ["starting", "running"] as const) {
    const service = { ...shop, state }
    expect(pressOf([service, other], notRunning)).toEqual({ does: "wait", service })
  }
})

it("[RUNAPP-002|unit|asks-the-agent] asks when none has a page", () => {
  const words = "Start this project’s app so I can open it."
  for (const services of [[], [worker]])
    expect(pressOf(services, notRunning)).toEqual({ does: "ask", words })
})

it("[RUNAPP-003|unit|its-port-is-taken] asks for another port", () => {
  const news = newsOf(pressed, list(shop, "port_taken"))
  if (news.is !== "trouble") throw new Error("nothing is taken")
  expect(news.trouble.why).toBe("port_taken")
  expect(pressOf([shop, other], news)).toEqual({
    does: "ask",
    words: "Start this project’s app on another port than 3000 so I can open it.",
  })
})

it("[RUNAPP-003|unit|did-not-start] says so, and asks to repair it next", () => {
  for (const state of ["failed", "ended", "stopped"] as const)
    expect(newsOf(pressed, list({ ...next, state }))).toEqual({
      is: "trouble",
      trouble: { why: "failed", serviceId: "shop", run: 2 },
    })
  for (const why of ["failed", "no_page"] as const)
    expect(pressOf([shop], { trouble: { why } })).toEqual({
      does: "ask",
      words: "The app didn’t start. Look at its log and get it running.",
      repairs: true,
    })
  expect(troubleWords({ why: "failed" })).toBe("The app didn’t start.")
  expect(troubleWords({ why: "no_page" })).toBe("The app hasn’t answered yet.")
})

it("[RUNAPP-003|unit|refused] says why, and starts it again next", () => {
  expect(newsOf(pressed, list(shop, "too_many"))).toEqual({
    is: "trouble",
    trouble: { why: "too_many", serviceId: "shop", run: 1, state: "stopped" },
  })
  expect(newsOf(pressed, { ...list(shop), services: [] })).toEqual({
    is: "trouble",
    trouble: { why: "gone" },
  })
  expect(pressOf([shop], { trouble: { why: "too_many" } }).does).toBe("start")
  expect(troubleWords({ why: "too_many" })).toBe("Too many are running. Stop one first.")
})

it("[RUNAPP-003|unit|a-late-answer] holds until it answers or is started again", () => {
  const late = noAnswer(pressed, [next])
  expect(late).toEqual({ why: "no_page", serviceId: "shop", run: 2 })
  expect(isStillTrue(late, [next])).toBe(true)
  expect(isStillTrue(late, [{ ...next, state: "answering" }])).toBe(false)
  expect(isStillTrue(late, [{ ...next, run: 3 }])).toBe(false)
  expect(isStillTrue({ why: "gone" }, [shop])).toBe(true)
})

it("[RUNAPP-003|unit|did-not-stop] says so while it stops, and asks when it can't", () => {
  const stopping = { ...shop, state: "stopping" } as const
  expect(pressOf([stopping], notRunning)).toEqual({ does: "start", service: stopping })
  const news = newsOf(pressed, list(stopping, "stopping"))
  if (news.is !== "trouble") throw new Error("nothing is refused")
  expect(troubleWords(news.trouble)).toBe("It’s still stopping. Try again in a moment.")
  expect(isStillTrue(news.trouble, [stopping])).toBe(true)
  expect(isStillTrue(news.trouble, [shop])).toBe(false)
  expect(pressOf([{ ...shop, state: "still_running" }], notRunning)).toEqual({
    does: "ask",
    words: "The app didn’t stop. End it, then start it again so I can open it.",
  })
})

it("[RUNAPP-004|unit|an-older-run-does-not-count] waits for a newer run", () => {
  for (const state of ["answering", "ended", "failed"] as const)
    expect(newsOf(pressed, list({ ...shop, state })).is).toBe("waiting")
  const up = { ...next, state: "answering" } as const
  expect(newsOf(pressed, list(up, "still_runs")).is).toBe("open")
  expect(newsOf(pressed, list({ ...next, state: "running" }, "still_runs")).is).toBe(
    "waiting",
  )
  expect(newsOf(pressed, { ...list(up), acts: { shop: "start" } }).is).toBe("waiting")
})

it("[RUNAPP-004|unit|another-page-opened-since] keeps a page opened since", () => {
  expect(mayOpenOver(pressed, null)).toBe(true)
  expect(mayOpenOver(pressed, "new")).toBe(false)
  expect(mayOpenOver({ ...pressed, beside: "old" }, "old")).toBe(true)
})
