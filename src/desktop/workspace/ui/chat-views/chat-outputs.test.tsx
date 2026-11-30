// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { FileTabs } from "../../model/chat-details"
import { useOwnedReads } from "./chat-outputs"

let host: HTMLDivElement
let root: Root
let reads: ReturnType<typeof useOwnedReads>

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => host.remove())

function Probe({ tabs }: { tabs: FileTabs }) {
  reads = useOwnedReads(tabs)
  return null
}

const pending = () => {
  const signals: AbortSignal[] = []
  const start = (signal: AbortSignal) => {
    signals.push(signal)
    return new Promise<never>(() => {})
  }
  return { signals, start }
}

it("aborts a read once its file is neither open nor in front, and every read when the view goes", async () => {
  await act(async () => root.render(<Probe tabs={{ open: ["a", "b"], active: "a" }} />))
  const { signals, start } = pending()
  void reads.run("a", start)
  void reads.run("b", start)
  await act(async () => root.render(<Probe tabs={{ open: ["a"], active: "a" }} />))
  expect(signals.map((signal) => signal.aborted)).toEqual([false, true])
  await act(async () => root.unmount())
  await new Promise((resolve) => setTimeout(resolve))
  expect(signals.map((signal) => signal.aborted)).toEqual([true, true])
})

it("keeps its reads through a remount in strict mode", async () => {
  await act(async () =>
    root.render(
      <StrictMode>
        <Probe tabs={{ open: ["a"], active: "a" }} />
      </StrictMode>,
    ),
  )
  const { signals, start } = pending()
  void reads.run("a", start)
  await act(async () =>
    root.render(
      <StrictMode>
        <Probe tabs={{ open: ["a"], active: "a" }} />
      </StrictMode>,
    ),
  )
  await new Promise((resolve) => setTimeout(resolve))
  expect(signals[0]?.aborted).toBe(false)
  await act(async () => root.unmount())
})

it("aborts the earlier read of the same file when it is read again", async () => {
  await act(async () => root.render(<Probe tabs={{ open: ["a"], active: "a" }} />))
  const { signals, start } = pending()
  void reads.run("a", start)
  void reads.run("a", start)
  expect(signals.map((signal) => signal.aborted)).toEqual([true, false])
  await act(async () => root.unmount())
})
