import { describe, expect, it, vi } from "vitest"
import { recordWindowFailures, wordlessFailure } from "./window-failures"

const chromium = (error: Error, ...frames: string[]) => {
  error.stack = [`${error.name}: ${error.message}`, ...frames].join("\n")
  return error
}
const frame = "    at parse (tauri://localhost/assets/index-a1.js:12:7)"

describe("[DEVRUN-009|test|no-words] a window's failure", () => {
  it("is told by its name and places, without its words", () => {
    const secret = "Unexpected token 'H', \"Hide at six\nat noon:1:2\" is not JSON"
    const error = chromium(new SyntaxError(secret), frame)
    expect(wordlessFailure(error)).toEqual({ message: "SyntaxError", details: frame })
  })

  it("is told the same in WebKit, whose stack has no words", () => {
    const error = new TypeError("Hide at six")
    error.stack = "parse@tauri://localhost/a.js:12:7\n@tauri://localhost/a.js:1:1"
    expect(wordlessFailure(error)).toEqual({ message: "TypeError", details: error.stack })
  })

  it("names what it was caused by and where it was drawn", () => {
    const cause = chromium(
      new RangeError("Hide"),
      "    at deep (tauri://localhost/b.js:3:4)",
    )
    const error = chromium(new Error("at six", { cause }), frame)
    Object.assign(error, { components: "Page < Library" })
    expect(wordlessFailure(error).details).toBe(
      `${frame}\nDrawn in: Page < Library\nCaused by: RangeError\n    at deep (tauri://localhost/b.js:3:4)`,
    )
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
      [{ message: "TypeError", details: frame }],
      [{ message: "RangeError", details: frame }],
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
})
