import { describe, expect, it } from "vitest"
import {
  isOver,
  lineOf,
  markOf,
  mayStop,
  pageOf,
  summaryOf,
  type Service,
  type ServiceState,
} from "./service"

const service = (state: ServiceState, more: Partial<Service> = {}): Service => ({
  serviceId: state,
  name: "Shop",
  command: "pnpm dev",
  port: 3000,
  run: 1,
  state,
  leftOver: false,
  startedAtMs: 1,
  ...more,
})

describe("how a service is shown", () => {
  it.each([
    ["starting", "waiting", "Starting", true],
    ["running", "waiting", "Waiting for port 3000", true],
    ["answering", "on", "pnpm dev", true],
    ["stopping", "waiting", "Stopping", false],
    ["still_running", "bad", "It didn’t stop. Try again.", true],
    ["stopped", "off", "Stopped", false],
    ["ended", "bad", "It ended by itself", false],
    ["failed", "bad", "It couldn’t start", false],
  ] as const)(
    "[SERVICES-010|test|each-state] %s has a mark, words and what can be done",
    (state, mark, words, stops) => {
      const shown = service(state)
      expect(markOf(shown)).toBe(mark)
      expect(lineOf(shown, undefined, undefined).words).toBe(words)
      expect(mayStop(shown)).toBe(stops)
      expect(isOver(shown) && mayStop(shown)).toBe(false)
    },
  )

  it("shows the command of what runs without a port", () => {
    const shown = service("running", { port: undefined })
    expect(lineOf(shown, undefined, undefined)).toEqual({
      words: "pnpm dev",
      isCommand: true,
    })
    expect(markOf(shown)).toBe("on")
  })

  it("says that something may still run", () => {
    expect(
      lineOf(service("stopped", { leftOver: true }), undefined, undefined).words,
    ).toBe("Stopped. Something it started may still run.")
  })

  it("shows what is being done before a refusal, and a refusal before the state", () => {
    const shown = service("stopped")
    expect(lineOf(shown, "start", "port_taken").words).toBe("Starting")
    expect(lineOf(shown, undefined, "port_taken").words).toBe(
      "Port 3000 is already in use.",
    )
    expect(
      lineOf(service("stopped", { port: undefined }), undefined, "port_taken").words,
    ).toBe("Its port is already in use.")
  })

  it("[SERVICES-010|test|opens-its-page] offers a page only while its port answers", () => {
    expect(pageOf(service("answering"))).toBe("http://localhost:3000/")
    expect(pageOf(service("answering", { port: undefined }))).toBeUndefined()
    expect(pageOf(service("running"))).toBeUndefined()
    expect(pageOf(service("stopped"))).toBeUndefined()
  })

  it("counts what is not over", () => {
    expect(summaryOf([service("answering"), service("still_running")])).toBe("2 running")
    expect(summaryOf([service("stopped"), service("failed")])).toBe("Nothing running")
  })
})
