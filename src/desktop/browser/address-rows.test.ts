import { describe, expect, it } from "vitest"
import { addressRows, shownAddress } from "./address-rows"

const visits = [
  { url: "https://x.com/home", title: "Home / X" },
  { url: "https://www.youtube.com/", title: "YouTube" },
]

describe("addressRows", () => {
  it("shows recent visits when nothing is typed", () => {
    expect(addressRows("", { visits }).map((row) => row.kind)).toEqual(["visit", "visit"])
  })

  it("searches first and asks in a chat second", () => {
    const rows = addressRows("best ramen", { visits })
    expect(rows[0]).toMatchObject({ kind: "search", query: "best ramen" })
    expect(rows[1]).toEqual({ kind: "ask", query: "best ramen" })
    expect(rows.slice(2).map((row) => row.kind)).toEqual(["visit", "visit"])
  })

  it("opens an address first and drops the same visit", () => {
    const rows = addressRows("x.com/home", { visits })
    expect(rows[0]).toEqual({ kind: "site", url: "https://x.com/home" })
    expect(rows.filter((row) => row.kind === "visit")).toHaveLength(1)
  })

  it("leaves out the chat row where nothing can ask", () => {
    expect(addressRows("hi", { canAsk: false }).map((row) => row.kind)).toEqual([
      "search",
    ])
  })
})

describe("shownAddress", () => {
  it("shows the host and the page title", () => {
    expect(shownAddress("https://www.youtube.com/", "YouTube")).toEqual({
      host: "youtube.com",
      rest: "YouTube",
    })
    expect(shownAddress("https://x.com/home", "Home / X")).toEqual({
      host: "x.com",
      rest: "Home / X",
    })
  })
})
