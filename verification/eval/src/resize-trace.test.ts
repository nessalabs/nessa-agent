import assert from "node:assert/strict"
import { test } from "node:test"
import { traceResizeLoops } from "./resize-trace.ts"

class Box {
  readonly tagName = "DIV"
  size: { width: number; height: number }
  readonly name: string
  constructor(name: string, width: number, height: number) {
    this.name = name
    this.size = { width, height }
  }
  getAttribute() {
    return this.name
  }
  getBoundingClientRect() {
    return this.size
  }
}

type Report = (targets: readonly Box[]) => void

function page() {
  const reports: Report[] = []
  let onError: (event: { message: string }) => void = () => {}
  class Observer {
    constructor(callback: ResizeObserverCallback) {
      reports.push((targets) =>
        callback(
          targets.map((target) => ({ target })) as never,
          this as unknown as ResizeObserver,
        ),
      )
    }
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  const window = {
    ResizeObserver: Observer as unknown as typeof ResizeObserver,
    addEventListener: (_: string, listener: typeof onError) => {
      onError = listener
    },
  }
  return { window, reports, fail: (message: string) => onError({ message }) }
}

function traced(act: (made: ReturnType<typeof page>) => void): readonly string[] {
  const made = page()
  const said: string[] = []
  const { error } = console
  Object.assign(globalThis, { window: made.window })
  console.error = (line: string) => said.push(line)
  try {
    traceResizeLoops()
    act(made)
  } finally {
    console.error = error
    Reflect.deleteProperty(globalThis, "window")
  }
  return said
}

const loop = "ResizeObserver loop completed with undelivered notifications."

test("a resize loop names the box that changed inside its own report", () => {
  const still = new Box("still", 10, 10)
  const grows = new Box("grows", 10, 10)
  const said = traced(({ window, reports, fail }) => {
    const observer = new window.ResizeObserver(() => {
      grows.size = { width: 10, height: 30 }
    })
    observer.observe(still as unknown as Element)
    observer.observe(grows as unknown as Element)
    reports[0]?.([still, grows])
    fail(loop)
  })
  assert.equal(said.length, 1)
  assert.match(said[0] ?? "", /div\.grows 10x10 to 10x30/)
  assert.doesNotMatch(said[0] ?? "", /still 10x10/)
})

test("a box no longer watched is not named, and other errors say nothing", () => {
  const gone = new Box("gone", 10, 10)
  const said = traced(({ window, reports, fail }) => {
    const observer = new window.ResizeObserver(() => {})
    observer.observe(gone as unknown as Element)
    reports[0]?.([gone])
    gone.size = { width: 20, height: 10 }
    observer.disconnect()
    fail("another error")
    fail(loop)
  })
  assert.equal(said.length, 1)
  assert.match(said[0] ?? "", /nothing$/)
})
