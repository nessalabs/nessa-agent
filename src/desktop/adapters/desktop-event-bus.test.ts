import { describe, expect, it, vi } from "vitest"
import { createDesktopEventBus } from "./desktop-event-bus"

describe("createDesktopEventBus", () => {
  it("delivers typed payloads to subscribers of that event only", () => {
    const bus = createDesktopEventBus()
    const places: string[] = []
    const reviews: string[] = []

    const stopPlace = bus.on("open-place", (place) => places.push(place))
    const stopReview = bus.on("open-review", (id) => reviews.push(id))

    bus.emit("open-place", "devices")
    bus.emit("open-review", "conv-1")

    expect(places).toEqual(["devices"])
    expect(reviews).toEqual(["conv-1"])

    stopPlace()
    stopReview()
  })

  it("supports events without a payload and stops delivering after unsubscribe", () => {
    const bus = createDesktopEventBus()
    const closed = vi.fn()
    const joined = vi.fn()

    const stopClose = bus.on("close-settings", closed)
    const stopJoin = bus.on("join-organization", joined)

    bus.emit("close-settings")
    bus.emit("join-organization", {})
    expect(closed).toHaveBeenCalledTimes(1)
    expect(joined).toHaveBeenCalledTimes(1)

    stopClose()
    stopJoin()
    bus.emit("close-settings")
    bus.emit("join-organization", {})
    expect(closed).toHaveBeenCalledTimes(1)
    expect(joined).toHaveBeenCalledTimes(1)
  })

  it("isolates separate bus instances and handles unsubscribe during emit", () => {
    const first = createDesktopEventBus()
    const second = createDesktopEventBus()
    const calls: string[] = []

    const stopA = first.on("open-settings", (at) => {
      calls.push(`a:${at.tab ?? ""}`)
      stopA()
    })
    first.on("open-settings", (at) => {
      calls.push(`b:${at.tab ?? ""}`)
    })
    second.on("open-settings", () => {
      calls.push("second")
    })

    first.emit("open-settings", { tab: "usage" })
    first.emit("open-settings", { tab: "accounts" })

    expect(calls).toEqual(["a:usage", "b:usage", "b:accounts"])
  })
})
