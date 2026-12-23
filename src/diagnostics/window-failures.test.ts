import { describe, expect, it, vi } from "vitest"
import { recordWindowFailures, wordlessFailure } from "./window-failures"

const chromium = (error: Error, ...frames: string[]) => {
  error.stack = [`${error.name}: ${error.message}`, ...frames].join("\n")
  return error
}
const frame = "    at parse (tauri://localhost/assets/index-a1.js:12:7)"
const place = "/assets/index-a1.js:12:7"

describe("[DEVRUN-009|test|no-words] a window's failure", () => {
  it("is told by its name and places, without its words", () => {
    const secret = "Unexpected token 'H', \"Hide at six\nat noon:1:2\" is not JSON"
    const error = chromium(new SyntaxError(secret), frame)
    expect(wordlessFailure(error)).toEqual({ message: "SyntaxError", details: place })
  })

  it("is told the same in WebKit, whose stack has no words", () => {
    const error = new TypeError("Hide at six")
    error.stack = [
      "parse@tauri://localhost/a.js:12:7",
      "@tauri://localhost/a.js:3:1",
      "async load@tauri://localhost/a.js:2:1",
      "module code@tauri://localhost/a.js:1:1",
    ].join("\n")
    expect(wordlessFailure(error)).toEqual({
      message: "TypeError",
      details: "/a.js:12:7\n/a.js:3:1\n/a.js:2:1\n/a.js:1:1",
    })
  })

  it.each([
    [
      "    at o.<computed> [as SECRET] (https://nessa.page/a.js?key=SECRET:1:2)",
      "/a.js:1:2",
    ],
    ["    at SECRET (http://localhost/src/a.tsx?t=SECRET:1:2)", "/src/a.tsx:1:2"],
    ["    at data:text/javascript,SECRET:1:2", ""],
    ["    at f (blob:https://nessa.page/SECRET.js:1:2)", ""],
    ["    at async https://nessa.page/a.js:1:2", "/a.js:1:2"],
    ["    at new Page (http://localhost/@fs/a.tsx:1:2)", "/@fs/a.tsx:1:2"],
    ["f@https://nessa.page/p#SECRET.js:1:2", ""],
    ["f@https://nessa.page/SECRET:1:2", ""],
  ])("tells only the place in %s", (line, details) => {
    expect(wordlessFailure(chromium(new Error("x"), line)).details).toBe(details)
  })

  it("is told without the words it had before they were changed", () => {
    const error = chromium(new Error("bad\nhttps://drive.example/Hide.js:1:2"), frame)
    error.message = "Later words"
    expect(wordlessFailure(error)).toEqual({ message: "Error", details: place })
  })

  it("names what it was caused by and where it was drawn", () => {
    const cause = chromium(
      new RangeError("Hide"),
      "    at deep (tauri://localhost/b.js:3:4)",
    )
    const error = chromium(new Error("at six", { cause }), frame)
    Object.assign(error, { components: "Page < Library" })
    expect(wordlessFailure(error).details).toBe(
      `${place}\nDrawn in: Page < Library\nCaused by: RangeError\n/b.js:3:4`,
    )
  })

  it("names the part of the window it was loading", () => {
    const error = Object.assign(chromium(new Error("x"), frame), { surface: "Library" })
    expect(wordlessFailure(error).details).toBe(`${place}\nLoading: Library`)
  })

  it("ends when a cause leads back to itself", () => {
    const error = new Error("round")
    error.stack = ""
    error.cause = error
    expect(wordlessFailure(error)).toEqual({ message: "Error", details: "" })
  })

  it.each(["Hide at six", { party: "Hide at six" }, undefined])(
    "never tells a thrown value itself",
    (thrown) => {
      expect(JSON.stringify(wordlessFailure(thrown))).not.toContain("Hide")
    },
  )

  it("never tells a name that is no plain word", () => {
    const error = new Error("x")
    error.name = "Hide at six"
    expect(JSON.stringify(wordlessFailure(error))).not.toContain("Hide")
  })
})

describe("[DEVRUN-009|test|each-kind-once] the window's records", () => {
  const listening = () => {
    const target = new EventTarget()
    const record = vi.fn(() => Promise.resolve())
    const stop = recordWindowFailures(target as unknown as Window, record)
    const fail = (error: unknown) =>
      target.dispatchEvent(Object.assign(new Event("error"), { error }))
    const reject = (reason: unknown) =>
      target.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason }))
    return { record, stop, fail, reject }
  }

  it("have an error nobody caught and a promise nobody awaited, each kind once", () => {
    const { record, stop, fail, reject } = listening()
    fail(chromium(new TypeError("one"), frame))
    fail(chromium(new TypeError("two"), frame))
    reject(chromium(new RangeError("three"), frame))
    expect(record.mock.calls).toEqual([
      [{ message: "TypeError", details: place }],
      [{ message: "RangeError", details: place }],
    ])
    stop()
    fail(new Error("later"))
    expect(record).toHaveBeenCalledTimes(2)
  })

  it("stop at fifty kinds, and leave out an event without an error", () => {
    const { record, fail } = listening()
    fail(undefined)
    fail(null)
    expect(record).not.toHaveBeenCalled()
    for (let at = 0; at < 60; at++)
      fail(chromium(new Error("x"), `    at f (tauri://localhost/a.js:${at}:1)`))
    expect(record).toHaveBeenCalledTimes(50)
  })

  it("say on the console when the host did not keep one", async () => {
    const said = vi.spyOn(console, "error").mockImplementation(() => {})
    const { record, fail } = listening()
    const refused = new Error("no host")
    record.mockRejectedValueOnce(refused)
    fail(chromium(new TypeError("Hide"), frame))
    await vi.waitFor(() => expect(said).toHaveBeenCalledOnce())
    expect(said.mock.calls[0]).toEqual([expect.any(String), refused])
    said.mockRestore()
  })
})
