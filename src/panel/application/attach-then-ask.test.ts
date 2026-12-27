import { describe, expect, it, vi } from "vitest"
import { attachThenAsk } from "./attach-then-ask"

function deferred<T>() {
  let settle!: (value: T) => void
  let fail!: (reason: unknown) => void
  const promise = new Promise<T>((done, broken) => {
    settle = done
    fail = broken
  })
  return { promise, settle, fail }
}

const settled = async () => {
  for (let turn = 0; turn < 5; turn += 1) await Promise.resolve()
}

describe("attachThenAsk", () => {
  it("asks only once every listener is really attached", async () => {
    const attaching = deferred<() => void>()
    const asked = vi.fn(() => Promise.resolve())

    attachThenAsk({
      listeners: [() => Promise.resolve(vi.fn()), () => attaching.promise],
      ask: asked,
    })
    await settled()
    expect(asked).not.toHaveBeenCalled()

    attaching.settle(vi.fn())
    await settled()
    expect(asked).toHaveBeenCalledOnce()
  })

  it("says the host can be heard from only when every listener can hear it", async () => {
    const attaching = deferred<() => void>()
    const order: string[] = []

    attachThenAsk({
      listeners: [() => Promise.resolve(vi.fn()), () => attaching.promise],
      ask: async () => {
        order.push("ask")
      },
      ready: () => order.push("ready"),
    })
    await settled()
    expect(order).toEqual([])

    attaching.settle(vi.fn())
    await settled()
    expect(order).toEqual(["ready", "ask"])
  })

  it("takes down the listeners that did attach when one of them fails", async () => {
    const first = vi.fn()
    const second = vi.fn()
    const failing = deferred<() => void>()
    const failed = vi.fn()
    const ready = vi.fn()
    const asked = vi.fn(() => Promise.resolve())

    attachThenAsk({
      listeners: [
        () => Promise.resolve(first),
        () => Promise.resolve(second),
        () => failing.promise,
      ],
      ask: asked,
      ready,
      failed,
    })
    await settled()
    failing.fail(new Error("listen() failed"))
    await settled()

    expect(failed).toHaveBeenCalledOnce()
    expect(first).toHaveBeenCalledOnce()
    expect(second).toHaveBeenCalledOnce()
    expect(ready).not.toHaveBeenCalled()
    expect(asked).not.toHaveBeenCalled()
  })

  it("takes down listeners that resolve after it was cancelled", async () => {
    const attaching = deferred<() => void>()
    const unlisten = vi.fn()
    const asked = vi.fn(() => Promise.resolve())

    const cancel = attachThenAsk({
      listeners: [() => attaching.promise],
      ask: asked,
    })
    cancel()
    attaching.settle(unlisten)
    await settled()

    expect(unlisten).toHaveBeenCalledOnce()
    expect(asked).not.toHaveBeenCalled()
  })

  it("releases what it holds when cancelled mid-registration", async () => {
    const held = vi.fn()
    const pending = deferred<() => void>()
    const late = vi.fn()

    const cancel = attachThenAsk({
      listeners: [() => Promise.resolve(held), () => pending.promise],
      ask: () => Promise.resolve(),
    })
    await settled()
    cancel()
    expect(held).toHaveBeenCalledOnce()

    pending.settle(late)
    await settled()
    expect(late).toHaveBeenCalledOnce()
  })

  it("takes down listeners it is holding when cancelled, and only once", async () => {
    const unlisten = vi.fn()
    const cancel = attachThenAsk({
      listeners: [() => Promise.resolve(unlisten)],
      ask: () => Promise.resolve(),
    })
    await settled()

    cancel()
    cancel()
    expect(unlisten).toHaveBeenCalledOnce()
  })

  it("keeps the listeners when only the snapshot fails", async () => {
    const first = vi.fn()
    const second = vi.fn()
    const failed = vi.fn()
    const ready = vi.fn()
    let live: (() => boolean) | undefined

    const cancel = attachThenAsk({
      listeners: [
        (alive) => {
          live = alive
          return Promise.resolve(first)
        },
        () => Promise.resolve(second),
      ],
      ask: () => Promise.reject(new Error("available_update failed")),
      ready,
      failed,
    })
    await settled()

    expect(ready).toHaveBeenCalledOnce()
    expect(failed).toHaveBeenCalledOnce()
    expect(first).not.toHaveBeenCalled()
    expect(second).not.toHaveBeenCalled()
    expect(live?.()).toBe(true)

    cancel()
    expect(first).toHaveBeenCalledOnce()
    expect(second).toHaveBeenCalledOnce()
  })

  it("tells the listeners and ask alike when nobody is listening any more", async () => {
    let fromListener: (() => boolean) | undefined
    let fromAsk: (() => boolean) | undefined

    const cancel = attachThenAsk({
      listeners: [
        (live) => {
          fromListener = live
          return Promise.resolve(vi.fn())
        },
      ],
      ask: (live) => {
        fromAsk = live
        return Promise.resolve()
      },
    })
    await settled()

    expect(fromListener?.()).toBe(true)
    expect(fromAsk?.()).toBe(true)
    cancel()
    expect(fromListener?.()).toBe(false)
    expect(fromAsk?.()).toBe(false)
  })
})
