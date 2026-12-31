import { expect, it } from "vitest"
import type { AgentTabsFollowed, FollowState, Following } from "@nessa/client/internal"
import { createAgentTabs, type BrowserAgentFollowClient } from "./agent-activity"

type Batch = {
  start: boolean
  changes: readonly AgentTabsFollowed[]
  more: boolean
}

interface FollowDriver {
  readonly client: BrowserAgentFollowClient
  push(tabs: readonly string[]): void
  state(next: FollowState): void
  finish(): void
  fail(error: Error): void
  readonly aborted: boolean
  readonly opened: number
}

function followDriver(): FollowDriver {
  let onState: ((state: FollowState) => void) | undefined
  let resolveNext: ((result: IteratorResult<Batch>) => void) | undefined
  let rejectNext: ((error: Error) => void) | undefined
  const queued: Batch[] = []
  let ended = false
  let aborted = false
  let opened = 0

  const client: BrowserAgentFollowClient = {
    window: {
      followAgentTabs(options) {
        opened += 1
        onState = options?.onState
        options?.signal?.addEventListener("abort", () => {
          aborted = true
          ended = true
          const pending = resolveNext
          resolveNext = undefined
          rejectNext = undefined
          pending?.({ value: undefined, done: true })
        })
        const iterator: Following<AgentTabsFollowed> = {
          [Symbol.asyncIterator]() {
            return iterator
          },
          next() {
            const next = queued.shift()
            if (next) return Promise.resolve({ value: next, done: false })
            if (ended) return Promise.resolve({ value: undefined, done: true })
            return new Promise((resolve, reject) => {
              resolveNext = resolve
              rejectNext = reject
            })
          },
          return() {
            ended = true
            return Promise.resolve({ value: undefined, done: true })
          },
          throw(error) {
            ended = true
            return Promise.reject(error)
          },
        }
        return iterator
      },
    },
  }

  return {
    client,
    push(tabs) {
      const batch: Batch = { start: true, changes: [{ tabs: [...tabs] }], more: false }
      if (resolveNext) {
        const resolve = resolveNext
        resolveNext = undefined
        rejectNext = undefined
        resolve({ value: batch, done: false })
        return
      }
      queued.push(batch)
    },
    state(next) {
      onState?.(next)
    },
    finish() {
      ended = true
      if (resolveNext) {
        const resolve = resolveNext
        resolveNext = undefined
        rejectNext = undefined
        resolve({ value: undefined, done: true })
      }
    },
    fail(error) {
      ended = true
      if (rejectNext) {
        const reject = rejectNext
        resolveNext = undefined
        rejectNext = undefined
        reject(error)
      }
    },
    get aborted() {
      return aborted
    },
    get opened() {
      return opened
    },
  }
}

const flush = async (): Promise<void> => {
  await Promise.resolve()
  await Promise.resolve()
}

it("holds a tab until the last release and replace updates the active set", () => {
  const agentTabs = createAgentTabs()
  const first = agentTabs.hold("web:1")
  const second = agentTabs.hold("web:1")
  expect(agentTabs.active("web:1")).toBe(true)
  first()
  expect(agentTabs.active("web:1")).toBe(true)
  second()
  expect(agentTabs.active("web:1")).toBe(false)
  agentTabs.replace(["web:2"])
  expect(agentTabs.active("web:2")).toBe(true)
  agentTabs.replace([])
  expect(agentTabs.active("web:2")).toBe(false)
  agentTabs.replace(["web:3"])
  agentTabs.clear()
  expect(agentTabs.active("web:3")).toBe(false)
  agentTabs.replace(["web:3"])
  expect(agentTabs.active("web:3")).toBe(true)
})

it("a replaced client and a stopped follow abort the stream and release the tint", async () => {
  const agentTabs = createAgentTabs()
  const first = followDriver()
  const second = followDriver()
  let emitClient: ((client: BrowserAgentFollowClient) => void) | undefined
  const stop = agentTabs.follow((listener) => {
    emitClient = listener
    listener(first.client)
    return () => {
      emitClient = undefined
    }
  })
  first.push(["web:4"])
  await flush()
  expect(agentTabs.active("web:4")).toBe(true)

  emitClient?.(second.client)
  expect(first.aborted).toBe(true)
  expect(agentTabs.active("web:4")).toBe(false)

  second.push(["web:5"])
  await flush()
  expect(agentTabs.active("web:5")).toBe(true)

  first.state("waiting")
  expect(agentTabs.active("web:5")).toBe(true)

  stop()
  expect(second.aborted).toBe(true)
  expect(agentTabs.active("web:5")).toBe(false)
})

it("a waiting state clears a tint before the next picture arrives", async () => {
  const agentTabs = createAgentTabs()
  const driver = followDriver()
  const stop = agentTabs.follow((listener) => {
    listener(driver.client)
    return () => {}
  })
  driver.push(["web:1"])
  await flush()
  expect(agentTabs.active("web:1")).toBe(true)

  driver.state("waiting")
  expect(agentTabs.active("web:1")).toBe(false)

  driver.push(["web:2"])
  await flush()
  expect(agentTabs.active("web:1")).toBe(false)
  expect(agentTabs.active("web:2")).toBe(true)

  stop()
  expect(agentTabs.active("web:2")).toBe(false)
})

it("a failed or cleanly ended stream clears active tints", async () => {
  const agentTabs = createAgentTabs()
  const failing = followDriver()
  const ending = followDriver()
  let emitClient: ((client: BrowserAgentFollowClient) => void) | undefined
  const stop = agentTabs.follow((listener) => {
    emitClient = listener
    listener(failing.client)
    return () => {
      emitClient = undefined
    }
  })

  failing.push(["web:1"])
  await flush()
  expect(agentTabs.active("web:1")).toBe(true)

  failing.fail(new Error("not_supported"))
  await flush()
  expect(agentTabs.active("web:1")).toBe(false)

  emitClient?.(ending.client)
  ending.push(["web:2"])
  await flush()
  expect(agentTabs.active("web:2")).toBe(true)

  ending.finish()
  await flush()
  expect(agentTabs.active("web:2")).toBe(false)

  stop()
})

it("a re-entrant stop during client swap does not open a leaked follow", async () => {
  const agentTabs = createAgentTabs()
  const first = followDriver()
  const second = followDriver()
  let emitClient: ((client: BrowserAgentFollowClient) => void) | undefined
  const stop = agentTabs.follow((listener) => {
    emitClient = listener
    listener(first.client)
    return () => {
      emitClient = undefined
    }
  })
  first.push(["web:1"])
  await flush()
  expect(agentTabs.active("web:1")).toBe(true)

  const unsubscribe = agentTabs.subscribe(() => {
    if (!agentTabs.active("web:1")) stop()
  })
  emitClient?.(second.client)
  unsubscribe()

  expect(first.aborted).toBe(true)
  expect(second.opened).toBe(0)
})
