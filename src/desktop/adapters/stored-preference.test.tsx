// @vitest-environment jsdom
/**
 * The preference every reader in the window shares: remembered where storage
 * allows, applied at once everywhere, and falling back rather than trusting a
 * stored value this build does not know.
 */
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { storedPreference } from "./stored-preference"

/** Storage the test controls: a map, which can be made to refuse reads or writes. */
const stored = new Map<string, string>()
const refuse = { read: false, write: false }
const storage = {
  getItem(key: string) {
    if (refuse.read) throw new Error("denied")
    return stored.get(key) ?? null
  },
  setItem(key: string, value: string) {
    if (refuse.write) throw new Error("quota")
    stored.set(key, value)
  },
}

const colour = storedPreference({
  key: "test.colour",
  event: "test:colour",
  parse: (value) => (value === "red" || value === "blue" ? value : "grey"),
  storage: () => storage,
})

let root: Root
let host: HTMLDivElement
const seen: string[][] = [[], []]
let choose: (next: "red" | "blue" | "grey") => void = () => {}

function Reader({ index }: { index: number }) {
  const [value, setValue] = colour.usePreference()
  seen[index].push(value)
  if (index === 0) choose = setValue
  return null
}

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  stored.clear()
  refuse.read = false
  refuse.write = false
  // Storage cleared, as another window would: no refused choice carries over.
  window.dispatchEvent(new StorageEvent("storage", { key: null }))
  seen[0] = []
  seen[1] = []
  host = document.createElement("div")
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
})

const mount = () =>
  act(() =>
    root.render(
      <StrictMode>
        <Reader index={0} />
        <Reader index={1} />
      </StrictMode>,
    ),
  )

describe("a stored preference", () => {
  it("starts on the fallback with nothing stored, or with something this build does not know", () => {
    mount()
    expect(seen[0].at(-1)).toBe("grey")
    stored.set("test.colour", "constructor")
    act(() => root.unmount())
    root = createRoot(host)
    mount()
    expect(seen[0].at(-1)).toBe("grey")
    stored.set("test.colour", "red")
    act(() => root.unmount())
    root = createRoot(host)
    mount()
    expect(seen[0].at(-1)).toBe("red")
  })

  it("remembers a choice and every reader in the window follows it at once", () => {
    mount()
    act(() => choose("blue"))
    expect(stored.get("test.colour")).toBe("blue")
    expect(seen[0].at(-1)).toBe("blue")
    expect(seen[1].at(-1)).toBe("blue")
  })

  it("still applies a choice in this window when storage refuses to keep it", () => {
    refuse.write = true
    mount()
    act(() => choose("red"))
    expect(seen[1].at(-1)).toBe("red")
  })

  it("reads the fallback when storage cannot be read at all", () => {
    stored.set("test.colour", "red")
    refuse.read = true
    mount()
    expect(seen[0].at(-1)).toBe("grey")
  })

  it("follows another window's change to its own key, and ignores other keys", () => {
    mount()
    stored.set("test.colour", "red")
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: "unrelated" }))
    })
    expect(seen[1].at(-1)).toBe("grey")
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: "test.colour" }))
    })
    expect(seen[1].at(-1)).toBe("red")
  })

  it("is read and chosen outside React as the hook does", () => {
    mount()
    expect(colour.current()).toBe("grey")
    act(() => colour.choose("blue"))
    expect(colour.current()).toBe("blue")
    expect(seen[0].at(-1)).toBe("blue")
    expect(seen[1].at(-1)).toBe("blue")
  })

  it("is followed outside React, until the reader stops", () => {
    const heard: string[] = []
    const stop = colour.follow((value) => heard.push(value))
    colour.choose("blue")
    stored.set("test.colour", "red")
    window.dispatchEvent(new StorageEvent("storage", { key: "test.colour" }))
    window.dispatchEvent(new StorageEvent("storage", { key: "test.other" }))
    stop()
    colour.choose("grey")
    expect(heard).toEqual(["blue", "red"])
  })

  it("works the next change out from a choice storage refused to keep", () => {
    mount()
    refuse.write = true
    act(() => colour.choose("red"))
    expect(colour.current()).toBe("red")
    expect(seen[1].at(-1)).toBe("red")
    // Another window's change to the key is what is in force after it.
    refuse.write = false
    stored.set("test.colour", "blue")
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: "test.colour" }))
    })
    expect(colour.current()).toBe("blue")
  })
})
