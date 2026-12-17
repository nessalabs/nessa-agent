// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { useVisibilityPoll, type VisibilityPollOptions } from "../index"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root

function setVisibilityState(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    value: state,
  })
}

function mount(children: React.ReactNode) {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  act(() => root.render(children))
}

function Harness(props: VisibilityPollOptions) {
  useVisibilityPoll(props)
  return null
}

afterEach(() => {
  if (root) act(() => root.unmount())
  host?.remove()
  setVisibilityState("visible")
  vi.restoreAllMocks()
  vi.useRealTimers()
})

it("polls on interval while visible, pauses when hidden, and refreshes on visible", () => {
  vi.useFakeTimers()
  const onPoll = vi.fn()

  mount(<Harness enabled intervalMs={1000} onPoll={onPoll} />)

  act(() => vi.advanceTimersByTime(2500))
  expect(onPoll).toHaveBeenCalledTimes(2)

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  act(() => vi.advanceTimersByTime(5000))
  expect(onPoll).toHaveBeenCalledTimes(2)

  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(onPoll).toHaveBeenCalledTimes(3)

  act(() => vi.advanceTimersByTime(1000))
  expect(onPoll).toHaveBeenCalledTimes(4)
})

it("resumes without an immediate refresh when refreshOnVisible is false", () => {
  vi.useFakeTimers()
  const onPoll = vi.fn()

  mount(<Harness enabled intervalMs={1000} onPoll={onPoll} refreshOnVisible={false} />)

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  act(() => vi.advanceTimersByTime(3000))
  expect(onPoll).not.toHaveBeenCalled()

  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(onPoll).not.toHaveBeenCalled()

  act(() => vi.advanceTimersByTime(1000))
  expect(onPoll).toHaveBeenCalledTimes(1)
})

it("supports focus and visibility refreshes without a periodic timer when intervalMs is 0", () => {
  vi.useFakeTimers()
  const onPoll = vi.fn()

  mount(
    <Harness enabled intervalMs={0} onPoll={onPoll} refreshOnFocus refreshOnVisible />,
  )

  act(() => vi.advanceTimersByTime(60_000))
  expect(onPoll).not.toHaveBeenCalled()

  act(() => {
    window.dispatchEvent(new Event("focus"))
  })
  expect(onPoll).toHaveBeenCalledTimes(1)

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(onPoll).toHaveBeenCalledTimes(2)
})

it("does not reset timers when onPoll identity changes and invokes the latest callback", () => {
  vi.useFakeTimers()
  const calls: string[] = []
  const setIntervalSpy = vi.spyOn(window, "setInterval")

  mount(
    <Harness
      enabled
      intervalMs={1000}
      onPoll={() => {
        calls.push("first")
      }}
    />,
  )
  act(() => vi.advanceTimersByTime(600))
  act(() =>
    root.render(
      <Harness
        enabled
        intervalMs={1000}
        onPoll={() => {
          calls.push("second")
        }}
      />,
    ),
  )

  expect(setIntervalSpy).toHaveBeenCalledTimes(1)
  act(() => vi.advanceTimersByTime(400))
  expect(calls).toEqual(["second"])
})

it("serializes async polls in after-settle mode and pauses while hidden", async () => {
  vi.useFakeTimers()
  let resolveFirst: (() => void) | undefined
  let count = 0
  const onPoll = vi.fn(() => {
    count += 1
    if (count === 1) {
      return new Promise<void>((resolve) => {
        resolveFirst = resolve
      })
    }
    return Promise.resolve()
  })

  mount(<Harness enabled intervalMs={1000} onPoll={onPoll} mode="after-settle" />)

  act(() => vi.advanceTimersByTime(1000))
  expect(onPoll).toHaveBeenCalledTimes(1)

  act(() => vi.advanceTimersByTime(5000))
  expect(onPoll).toHaveBeenCalledTimes(1)

  await act(async () => {
    resolveFirst?.()
    await Promise.resolve()
  })

  act(() => vi.advanceTimersByTime(999))
  expect(onPoll).toHaveBeenCalledTimes(1)
  await act(async () => {
    vi.advanceTimersByTime(1)
    await Promise.resolve()
  })
  expect(onPoll).toHaveBeenCalledTimes(2)

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  act(() => vi.advanceTimersByTime(5000))
  expect(onPoll).toHaveBeenCalledTimes(2)

  setVisibilityState("visible")
  await act(async () => {
    document.dispatchEvent(new Event("visibilitychange"))
    await Promise.resolve()
  })
  expect(onPoll).toHaveBeenCalledTimes(3)
})

it("stops polling and cleans up listeners when disabled or unmounted", () => {
  vi.useFakeTimers()
  const onPoll = vi.fn()
  const addWindow = vi.spyOn(window, "addEventListener")
  const removeWindow = vi.spyOn(window, "removeEventListener")
  const addDoc = vi.spyOn(document, "addEventListener")
  const removeDoc = vi.spyOn(document, "removeEventListener")

  mount(
    <Harness enabled intervalMs={1000} onPoll={onPoll} refreshOnFocus refreshOnVisible />,
  )

  const focusAdded = addWindow.mock.calls.filter(([event]) => event === "focus")
  const visAdded = addDoc.mock.calls.filter(([event]) => event === "visibilitychange")
  expect(focusAdded).toHaveLength(1)
  expect(visAdded).toHaveLength(1)

  act(() =>
    root.render(
      <Harness
        enabled={false}
        intervalMs={1000}
        onPoll={onPoll}
        refreshOnFocus
        refreshOnVisible
      />,
    ),
  )

  const focusRemoved = removeWindow.mock.calls.filter(([event]) => event === "focus")
  const visRemoved = removeDoc.mock.calls.filter(
    ([event]) => event === "visibilitychange",
  )
  expect(focusRemoved).toHaveLength(1)
  expect(visRemoved).toHaveLength(1)

  act(() => {
    window.dispatchEvent(new Event("focus"))
    vi.advanceTimersByTime(5000)
  })
  expect(onPoll).not.toHaveBeenCalled()
})

it("keeps interval polling alive if onPoll throws on visibility resume or rejects", async () => {
  vi.useFakeTimers()
  let calls = 0
  const onPoll = vi.fn(() => {
    calls += 1
    if (calls === 1) throw new Error("transient sync error")
    if (calls === 2) return Promise.reject(new Error("transient async error"))
    return undefined
  })

  mount(<Harness enabled intervalMs={1000} onPoll={onPoll} refreshOnVisible />)

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(onPoll).toHaveBeenCalledTimes(1)

  await act(async () => {
    vi.advanceTimersByTime(1000)
    await Promise.resolve()
  })
  expect(onPoll).toHaveBeenCalledTimes(2)

  act(() => {
    vi.advanceTimersByTime(1000)
  })
  expect(onPoll).toHaveBeenCalledTimes(3)
})

it("starts with a poll when immediate, and counts the interval from when it settles", async () => {
  vi.useFakeTimers()
  let settle: () => void = () => undefined
  const onPoll = vi.fn(
    () =>
      new Promise<void>((resolve) => {
        settle = resolve
      }),
  )

  mount(
    <Harness enabled intervalMs={1000} onPoll={onPoll} mode="after-settle" immediate />,
  )
  expect(onPoll).toHaveBeenCalledTimes(1)

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(onPoll).toHaveBeenCalledTimes(1)

  act(() => vi.advanceTimersByTime(500))
  await act(async () => settle())
  act(() => vi.advanceTimersByTime(999))
  expect(onPoll).toHaveBeenCalledTimes(1)
  act(() => vi.advanceTimersByTime(1))
  expect(onPoll).toHaveBeenCalledTimes(2)
  await act(async () => settle())
})

it("waits for the window to show before an immediate first poll", () => {
  vi.useFakeTimers()
  const onPoll = vi.fn()
  setVisibilityState("hidden")

  mount(
    <Harness enabled intervalMs={1000} onPoll={onPoll} mode="after-settle" immediate />,
  )
  act(() => vi.advanceTimersByTime(3000))
  expect(onPoll).not.toHaveBeenCalled()

  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(onPoll).toHaveBeenCalledTimes(1)
})
