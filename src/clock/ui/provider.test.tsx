// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { ClockProvider, useClock, useElapsed, useNow } from "../index"
import { createClockStore } from "./provider"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root

function mount(children: React.ReactNode) {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  act(() => root.render(children))
}

function setVisibilityState(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    value: state,
  })
}

afterEach(() => {
  if (root) act(() => root.unmount())
  host?.remove()
  setVisibilityState("visible")
  vi.restoreAllMocks()
  vi.useRealTimers()
})

function Reader({ name, interval }: { name: string; interval: number }) {
  const now = useNow(interval)
  return <output data-testid={name}>{now}</output>
}

it("keeps the actual hook snapshot stable when injected time crosses a label bucket across React reads", () => {
  let reads = 0
  const now = () => (reads++ === 0 ? 999 : 1000)
  const errors = vi.spyOn(console, "error").mockImplementation(() => {})

  mount(
    <ClockProvider now={now} elapsed={now}>
      <Reader name="clock" interval={1000} />
    </ClockProvider>,
  )

  expect(reads).toBeGreaterThan(0)
  expect(errors.mock.calls.flat().join(" ")).not.toContain(
    "The result of getSnapshot should be cached to avoid an infinite loop",
  )
})

it("publishes timer ticks to same-interval readers without mixing provider clocks", () => {
  vi.useFakeTimers()
  let firstNow = 10
  let secondNow = 20
  const setTimeoutSpy = vi.spyOn(window, "setTimeout")

  mount(
    <>
      <ClockProvider now={() => firstNow} elapsed={() => firstNow}>
        <Reader name="first-a" interval={1000} />
        <Reader name="first-b" interval={1000} />
      </ClockProvider>
      <ClockProvider now={() => secondNow} elapsed={() => secondNow}>
        <Reader name="second" interval={1000} />
      </ClockProvider>
    </>,
  )

  expect(setTimeoutSpy).toHaveBeenCalledTimes(2)
  expect(host.querySelector('[data-testid="first-a"]')?.textContent).toBe("10")
  expect(host.querySelector('[data-testid="first-b"]')?.textContent).toBe("10")
  expect(host.querySelector('[data-testid="second"]')?.textContent).toBe("20")

  firstNow = 11
  secondNow = 21
  act(() => vi.advanceTimersByTime(1000))

  expect(host.querySelector('[data-testid="first-a"]')?.textContent).toBe("11")
  expect(host.querySelector('[data-testid="first-b"]')?.textContent).toBe("11")
  expect(host.querySelector('[data-testid="second"]')?.textContent).toBe("21")
})

it("keeps a retired timer from changing the remounted snapshot", async () => {
  vi.useFakeTimers()
  let currentTime = 10
  let afterSnapshotRead: (() => void) | undefined
  const now = () => {
    const callback = afterSnapshotRead
    afterSnapshotRead = undefined
    callback?.()
    return currentTime
  }
  const callbacks: Array<() => void> = []
  const originalSetTimeout = window.setTimeout.bind(window)
  const setTimeoutSpy = vi.spyOn(window, "setTimeout")
  setTimeoutSpy.mockImplementation(((callback: TimerHandler, delay?: number) => {
    if (typeof callback === "function") callbacks.push(callback as () => void)
    return originalSetTimeout(callback, delay)
  }) as typeof window.setTimeout)
  const renders = { reader: 0, probe: 0 }
  let setReaderVisible: (visible: boolean) => void = () => {}
  let setProbeVisible: (visible: boolean) => void = () => {}
  const CountedReader = React.memo(function CountedReader({
    name,
  }: {
    name: "reader" | "probe"
  }) {
    const current = useNow(1000)
    renders[name] += 1
    return <output data-testid={name}>{current}</output>
  })
  function Parent() {
    const [readerVisible, setReaderVisibleState] = React.useState(true)
    const [probeVisible, setProbeVisibleState] = React.useState(false)
    setReaderVisible = setReaderVisibleState
    setProbeVisible = setProbeVisibleState
    return (
      <ClockProvider now={now} elapsed={now}>
        {readerVisible ? <CountedReader name="reader" /> : null}
        {probeVisible ? <CountedReader name="probe" /> : null}
      </ClockProvider>
    )
  }

  mount(<Parent />)
  expect(callbacks).toHaveLength(1)
  act(() => setReaderVisible(false))
  act(() => setReaderVisible(true))
  expect(callbacks).toHaveLength(2)

  currentTime = 1010
  const readerRendersBeforeParentUpdate = renders.reader
  let retiredCallbackDelivered = false
  afterSnapshotRead = () => {
    retiredCallbackDelivered = true
    callbacks[0]()
  }
  await act(async () => {
    React.startTransition(() => setProbeVisible(true))
    await Promise.resolve()
  })

  expect(retiredCallbackDelivered).toBe(true)
  expect(renders.reader).toBe(readerRendersBeforeParentUpdate)
  expect(renders.probe).toBe(1)
  expect(host.querySelector('[data-testid="reader"]')?.textContent).toBe("10")

  const readerRendersBeforeCurrentTick = renders.reader
  const probeRendersBeforeCurrentTick = renders.probe
  act(() => callbacks[1]())

  expect(renders.reader).toBe(readerRendersBeforeCurrentTick + 1)
  expect(renders.probe).toBe(probeRendersBeforeCurrentTick + 1)
  expect(host.querySelector('[data-testid="reader"]')?.textContent).toBe("1010")
})

it("reads the elapsed clock the caller supplied", () => {
  function Stamp() {
    const elapsed = useElapsed()
    return <output data-testid="elapsed">{elapsed()}</output>
  }
  const reads: number[] = []
  mount(
    <ClockProvider
      now={() => 1}
      elapsed={() => {
        reads.push(1)
        return 7
      }}
    >
      <Stamp />
    </ClockProvider>,
  )
  expect(host.querySelector('[data-testid="elapsed"]')?.textContent).toBe("7")
  expect(reads).toEqual([1])
})

it("keeps the process clock out of the provider", () => {
  const source = readFileSync("src/clock/ui/provider.tsx", "utf8")
  const provider = source.slice(source.indexOf("export function ClockProvider"))
  expect(provider).not.toContain("performance")
  expect(provider).toContain("elapsed: () => number")
  expect(provider).not.toMatch(/elapsed\??\s*=/)
})

it("reads the injected clock without subscribing to a tick", () => {
  function Stamp() {
    const now = useClock()
    return <output data-testid="stamp">{now()}</output>
  }
  mount(
    <ClockProvider now={() => 42} elapsed={() => 42}>
      <Stamp />
    </ClockProvider>,
  )
  expect(host.querySelector('[data-testid="stamp"]')?.textContent).toBe("42")
})

it("replaces interval and provider subscriptions with the current clock", () => {
  vi.useFakeTimers()
  const firstNow = () => 100
  const secondNow = () => 200
  const setTimeoutSpy = vi.spyOn(window, "setTimeout")
  const clearTimeoutSpy = vi.spyOn(window, "clearTimeout")
  const render = (now: () => number, interval: number) =>
    act(() =>
      root.render(
        <ClockProvider now={now} elapsed={now}>
          <Reader name="clock" interval={interval} />
        </ClockProvider>,
      ),
    )

  mount(
    <ClockProvider now={firstNow} elapsed={firstNow}>
      <Reader name="clock" interval={1000} />
    </ClockProvider>,
  )
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("100")

  render(firstNow, 2000)
  expect(setTimeoutSpy).toHaveBeenCalledTimes(2)
  expect(clearTimeoutSpy).toHaveBeenCalledTimes(1)
  render(secondNow, 2000)
  expect(setTimeoutSpy).toHaveBeenCalledTimes(3)
  expect(clearTimeoutSpy).toHaveBeenCalledTimes(2)
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("200")
})

it("pauses ticks while the document is hidden and emits and reschedules on visible", () => {
  vi.useFakeTimers()
  let current = 1000

  mount(
    <ClockProvider now={() => current} elapsed={() => current}>
      <Reader name="clock" interval={1000} />
    </ClockProvider>,
  )

  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("1000")

  setVisibilityState("hidden")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })

  current = 5000
  act(() => vi.advanceTimersByTime(10_000))
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("1000")

  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("5000")

  current = 6000
  act(() => vi.advanceTimersByTime(1000))
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("6000")
})

it("does not schedule timers when mounted while hidden and catches up on visible", () => {
  vi.useFakeTimers()
  setVisibilityState("hidden")
  let current = 1000
  const setTimeoutSpy = vi.spyOn(window, "setTimeout")

  mount(
    <ClockProvider now={() => current} elapsed={() => current}>
      <Reader name="clock" interval={1000} />
    </ClockProvider>,
  )

  expect(setTimeoutSpy).not.toHaveBeenCalled()
  current = 2500
  act(() => vi.advanceTimersByTime(5000))
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("1000")

  setVisibilityState("visible")
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"))
  })
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("2500")
  expect(setTimeoutSpy).toHaveBeenCalledTimes(1)
})

it("aligns minute-scale intervals to boundaries of the injected clock", () => {
  vi.useFakeTimers()
  let current = 120_000 + 17_000
  const setTimeoutSpy = vi.spyOn(window, "setTimeout")

  mount(
    <ClockProvider now={() => current} elapsed={() => current}>
      <Reader name="clock" interval={60_000} />
    </ClockProvider>,
  )

  expect(setTimeoutSpy).toHaveBeenLastCalledWith(expect.any(Function), 43_000)

  current = 180_000
  act(() => vi.advanceTimersByTime(42_999))
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("137000")

  act(() => vi.advanceTimersByTime(1))
  expect(host.querySelector('[data-testid="clock"]')?.textContent).toBe("180000")
  expect(setTimeoutSpy).toHaveBeenLastCalledWith(expect.any(Function), 60_000)
})

it("falls back to the raw interval for frozen, zero, and negative clocks without spinning", () => {
  vi.useFakeTimers()
  const setTimeoutSpy = vi.spyOn(window, "setTimeout")

  for (const value of [0, -5000, 60_000]) {
    setTimeoutSpy.mockClear()
    mount(
      <ClockProvider now={() => value} elapsed={() => value}>
        <Reader name="clock" interval={60_000} />
      </ClockProvider>,
    )
    expect(setTimeoutSpy).toHaveBeenLastCalledWith(expect.any(Function), 60_000)
    act(() => root.unmount())
    host.remove()
  }

  let frozen = 12_345
  setTimeoutSpy.mockClear()
  mount(
    <ClockProvider now={() => frozen} elapsed={() => frozen}>
      <Reader name="clock" interval={60_000} />
    </ClockProvider>,
  )
  expect(setTimeoutSpy).toHaveBeenLastCalledWith(expect.any(Function), 47_655)
  act(() => vi.advanceTimersByTime(47_655))
  expect(setTimeoutSpy).toHaveBeenLastCalledWith(expect.any(Function), 47_655)
  frozen = 60_000
  act(() => vi.advanceTimersByTime(47_655))
  expect(setTimeoutSpy).toHaveBeenLastCalledWith(expect.any(Function), 60_000)
})

it("removes the visibilitychange listener when the last subscriber unsubscribes", () => {
  vi.useFakeTimers()
  const addSpy = vi.spyOn(document, "addEventListener")
  const removeSpy = vi.spyOn(document, "removeEventListener")

  mount(
    <ClockProvider now={() => 1000} elapsed={() => 1000}>
      <Reader name="a" interval={1000} />
      <Reader name="b" interval={1000} />
    </ClockProvider>,
  )

  const added = addSpy.mock.calls.filter(([event]) => event === "visibilitychange")
  expect(added).toHaveLength(1)

  act(() => root.unmount())

  const removed = removeSpy.mock.calls.filter(([event]) => event === "visibilitychange")
  expect(removed).toHaveLength(1)
  expect(removed[0]?.[1]).toBe(added[0]?.[1])
})

it("does not let a retired generation cancel a newer generation's timer during emit", () => {
  vi.useFakeTimers()
  let current = 1000
  const store = createClockStore(1000, () => current)
  let secondTicks = 0
  let unsubSecond: (() => void) | undefined

  const unsubFirst = store.subscribe(() => {
    unsubFirst()
    unsubSecond = store.subscribe(() => {
      secondTicks += 1
    })
  })

  current = 2000
  vi.advanceTimersByTime(1000)
  current = 3000
  vi.advanceTimersByTime(1000)

  expect(secondTicks).toBe(1)
  unsubSecond?.()
})
