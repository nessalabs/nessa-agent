// @vitest-environment jsdom
import { act, StrictMode, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { CloudRefused } from "../model/refusal"
import { CloudProvider, useHeld, type HeldControls } from "./cloud-sources"

let host: HTMLElement
let root: Root
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  host = document.createElement("div")
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  vi.unstubAllGlobals()
})
const render = (tree: ReactNode) => act(() => root.render(tree))
const shown = () => host.textContent

interface Asked {
  readonly answer: (value: string) => Promise<void>
  readonly fail: (error: Error) => Promise<void>
}

function fakePart() {
  const reads: Asked[] = []
  const presses: {
    id: string
    change: string
    settle: (error?: Error) => Promise<void>
  }[] = []
  const listeners = new Set<() => void>()
  const settled = <T,>(run: (value: T) => void) => {
    return (value: T) => act(async () => run(value))
  }
  return {
    reads,
    presses,
    listeners,
    ports: {
      read: () =>
        new Promise<string>((resolve, reject) => {
          reads.push({ answer: settled(resolve), fail: settled(reject) })
        }),
      change: (id: string, change: string) =>
        new Promise<void>((resolve, reject) => {
          const settle = settled((error?: Error) => (error ? reject(error) : resolve()))
          presses.push({ id, change, settle: (error) => settle(error) })
        }),
      follow: (changed: () => void) => {
        listeners.add(changed)
        return () => listeners.delete(changed)
      },
    },
  }
}

let held: HeldControls<string, string>
function Screen({ part, id }: { part: ReturnType<typeof fakePart>; id: string }) {
  held = useHeld<string, string>(id, part.ports)
  return (
    <p>
      {held.read.kind === "read" ? held.read.value : held.read.kind}, {held.change.kind}
    </p>
  )
}

const none = undefined
let made = 0
const newId = () => `press-${(made += 1)}`
const windowOf = (part: ReturnType<typeof fakePart>, id = "one") => (
  <StrictMode>
    <CloudProvider sources={none} newId={newId}>
      <Screen part={part} id={id} />
    </CloudProvider>
  </StrictMode>
)

describe("a screen's hold on a cloud part", () => {
  it("[CLOUDUI-003|test|reopened-screen] takes only the answer to what it asks now", async () => {
    const part = fakePart()
    render(windowOf(part))
    await part.reads.at(-1)?.answer("first")
    expect(shown()).toContain("first")
    const late = part.reads.length
    act(() => held.reread())
    render(windowOf(part, "two"))
    await part.reads[late]?.answer("late")
    expect(shown()).not.toMatch(/first|late/)
    await part.reads.at(-1)?.answer("second")
    expect(shown()).toContain("second")
    expect(part.listeners.size).toBe(1)
    render(null)
    expect(part.listeners.size).toBe(0)
  })

  it("[CLOUDUI-001|test|try-again] sends the same press again after a lost answer", async () => {
    const part = fakePart()
    render(windowOf(part))
    await part.reads.at(-1)?.answer("before")
    act(() => expect(held.send("go")).toBe(true))
    act(() => expect(held.send("go")).toBe(false))
    await part.presses[0]?.settle(new CloudRefused({ kind: "unanswered" }))
    expect(held.change.kind).toBe("unsure")
    act(() => expect(held.send("other")).toBe(false))
    act(() => expect(held.retry()).toBe(true))
    expect(part.presses.map(({ id, change }) => [id, change])).toEqual([
      [part.presses[0]?.id, "go"],
      [part.presses[0]?.id, "go"],
    ])
  })

  it("[CLOUDUI-002|test|settled-by-reading] is settled by the read after it, not by its answer", async () => {
    const part = fakePart()
    render(windowOf(part))
    await part.reads.at(-1)?.answer("before")
    act(() => held.reread())
    const early = part.reads.at(-1)
    act(() => void held.send("go"))
    await part.presses[0]?.settle()
    await early?.answer("before")
    expect(held.change.kind).toBe("confirming")
    await part.reads.at(-1)?.answer("after")
    expect(shown()).toBe("after, none")
  })
})
