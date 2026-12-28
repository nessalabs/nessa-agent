// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { MadeKey, OutsideKeysGateway } from "../adapters/outside-keys-gateway"
import type { OutsideKey } from "../model/outside-keys"
import { ClipboardProvider } from "../../../conversation"
import { OutsideApps } from "./outside-apps"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

function fake(keys: OutsideKey[] = []) {
  const made: { name: string; scope: string; requestId: string }[] = []
  const answers: ReturnType<typeof deferred<MadeKey>>[] = []
  const gateway: OutsideKeysGateway = {
    list: vi.fn(async () => [...keys]),
    make: vi.fn((name, scope, requestId) => {
      made.push({ name, scope, requestId })
      const answer = deferred<MadeKey>()
      answers.push(answer)
      return answer.promise
    }),
    revoke: vi.fn(async (credentialId: string) => {
      keys = keys.filter((key) => key.credentialId !== credentialId)
    }),
  }
  return { gateway, made, answers, add: (key: OutsideKey) => keys.push(key) }
}

let ids = 0
async function show(
  gateway: OutsideKeysGateway,
  write: (text: string) => Promise<void> = async () => {},
) {
  ids = 0
  await act(async () => {
    root.render(
      <ClockProvider now={() => 1000} elapsed={() => 1000}>
        <ClipboardProvider write={write}>
          <OutsideApps gateway={gateway} requestId={() => `req-${++ids}`} />
        </ClipboardProvider>
      </ClockProvider>,
    )
  })
}

function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("missing")
  return value
}

const q = (selector: string) => container.querySelector<HTMLElement>(selector)

async function click(selector: string) {
  await act(async () => must(q(selector)).click())
}

async function type(value: string) {
  const input = q("[data-outside-key-name]") as HTMLInputElement
  await act(async () => {
    const set = must(
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set,
    )
    set.call(input, value)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("says a key the gateway no longer knows has to be made again", async () => {
  const { gateway } = fake([
    { credentialId: "c1", name: "Board", scope: "outdated", issuedAt: 1 },
  ])
  await show(gateway)
  expect(q('[data-outside-key="c1"]')?.textContent).toContain(
    "No longer works. Make a new key",
  )
})

it("makes a key, shows its secret once, and lists it", async () => {
  const { gateway, made, answers, add } = fake()
  await show(gateway)
  expect(container.textContent).toContain("No keys yet")
  await click("[data-outside-key-open]")
  await type("Dashboard")
  await click("[data-outside-key-make]")
  expect(made).toEqual([{ name: "Dashboard", scope: "health", requestId: "req-1" }])
  add({ credentialId: "c1", name: "Dashboard", scope: "health", issuedAt: 1 })
  await act(async () =>
    must(answers[0]).resolve({ credentialId: "c1", secret: "s3cret" }),
  )
  expect(q("[data-outside-key-secret]")?.textContent).toBe("s3cret")
  expect(
    q("[data-outside-key-secret]")?.closest('[data-slot="settings-row-label"]'),
  ).toBeNull()
  expect(q('[data-outside-key="c1"]')).not.toBeNull()
  await click("[data-outside-key-done]")
  expect(container.textContent).not.toContain("s3cret")
})

it("drops an answer that arrives after the dialog closed, and still lists the key", async () => {
  const { gateway, answers, add } = fake()
  await show(gateway)
  await click("[data-outside-key-open]")
  await type("Late")
  await click("[data-outside-key-make]")
  await click("[data-outside-key-cancel]")
  add({ credentialId: "c2", name: "Late", scope: "health", issuedAt: 2 })
  await act(async () =>
    must(answers[0]).resolve({ credentialId: "c2", secret: "late-secret" }),
  )
  expect(container.textContent).not.toContain("late-secret")
  expect(q('[data-outside-key="c2"]')).not.toBeNull()
})

it("retries a refused make with the same request", async () => {
  const { gateway, made, answers } = fake()
  await show(gateway)
  await click("[data-outside-key-open]")
  await type("Board")
  await click("[data-outside-key-make]")
  await act(async () => must(answers[0]).reject(new Error("the gateway went away")))
  expect(q("[data-outside-key-failure]")?.textContent).toContain("the gateway went away")
  await click("[data-outside-key-make]")
  expect(made.map((each) => each.requestId)).toEqual(["req-1", "req-1"])
  await act(async () => must(answers[1]).resolve({ credentialId: "c3" }))
  expect(container.textContent).toContain("Secret already shown.")
})

it("revokes a key and reads the list again", async () => {
  const { gateway } = fake([
    { credentialId: "c4", name: "Old", scope: "chats", issuedAt: 4 },
  ])
  await show(gateway)
  expect(q('[data-outside-key="c4"]')?.textContent).toContain(
    "Starts and reads its own chats",
  )
  await click('[data-outside-key-revoke="c4"]')
  expect(gateway.revoke).toHaveBeenCalledWith("c4", "req-1")
  expect(q('[data-outside-key="c4"]')).toBeNull()
})

it("copies the secret through the host's clipboard, and says when it is refused", async () => {
  const { gateway, answers } = fake()
  const written: string[] = []
  let refuse = false
  await show(gateway, async (text) => {
    if (refuse) throw new Error("no clipboard here")
    written.push(text)
  })
  await click("[data-outside-key-open]")
  await type("Board")
  await click("[data-outside-key-make]")
  await act(async () => must(answers[0]).resolve({ credentialId: "c5", secret: "k5" }))
  await click("[data-outside-key-copy]")
  expect(written).toEqual(["k5"])
  expect(q("[data-outside-key-copy]")?.textContent).toBe("Copied")
  refuse = true
  await click("[data-outside-key-copy]")
  expect(q("[data-outside-key-problem]")?.textContent).toContain("no clipboard here")
})
