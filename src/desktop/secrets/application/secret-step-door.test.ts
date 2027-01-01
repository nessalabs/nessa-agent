import { describe, expect, it, vi } from "vitest"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { withKeyNames } from "./key-names"
import { SecretStepDoor, type StepCode } from "./secret-step-door"
import { SecretStepRun } from "./secret-step-run"

const key = `sk-proj-${"aB3dE6gH9jK2mN5pQ8".repeat(2)}`
const parts = { SecretStepRun }

function waiting() {
  let resolve: (found: typeof parts) => void = () => {}
  let reject: (cause: Error) => void = () => {}
  const promise = new Promise<typeof parts>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

function door(first = "") {
  let text = first
  let edits = 0
  let loaded: typeof parts | undefined
  let asked = waiting()
  const request = vi.fn(() => asked.promise)
  const send = vi.fn(() => void (text = ""))
  const code: StepCode = { request, loaded: () => loaded }
  const made = new SecretStepDoor(code, {
    gateway: withKeyNames(sampleSecretsGateway()),
    sessionId: "s",
    unlock: async () => true,
    draftText: () => text,
    hold: () => {
      const held = edits
      return () => edits === held
    },
    replaceDraft: (next) => void (text = next),
    send,
  })
  made.typed(text)
  return {
    made,
    send,
    request,
    text: () => text,
    edited: () => void (edits += 1),
    type(next: string) {
      text = next
      edits += 1
      made.typed(next)
    },
    async arrives() {
      loaded = parts
      asked.resolve(parts)
      await vi.waitFor(() => expect(made.snapshot().kind).toBe("open"))
    },
    async breaks() {
      asked.reject(new Error("gone"))
      await asked.promise.catch(() => {})
      await Promise.resolve()
      asked = waiting()
    },
    at: () => {
      const view = made.snapshot()
      return view.kind === "open" ? view.step.at : view.kind
    },
  }
}

describe("a message sent before the check for keys is there", () => {
  it("[NAMEDSECRET-003|test|sent-before-the-check] waits, then goes once", async () => {
    const one = door()
    expect(one.request).not.toHaveBeenCalled()
    one.type("hello")
    expect(one.request).toHaveBeenCalled()
    one.made.press()
    one.made.press()
    expect(one.send).not.toHaveBeenCalled()
    await one.arrives()
    expect(one.send).toHaveBeenCalledTimes(1)
  })

  it("[NAMEDSECRET-003|test|sent-before-the-check] asks about its key", async () => {
    const one = door(`use ${key}`)
    one.made.press()
    await one.arrives()
    expect(one.at()).toBe("asking")
    expect(one.send).not.toHaveBeenCalled()
    one.made.tell({ type: "keep", keepIn: "memory" })
    await vi.waitFor(() => expect(one.send).toHaveBeenCalledTimes(1))
  })

  it("[NAMEDSECRET-003|test|sent-before-the-check] is not sent once it was changed", async () => {
    const one = door("hello")
    one.made.press()
    one.type("hello there")
    one.type("hello")
    await one.arrives()
    expect(one.send).not.toHaveBeenCalled()
    const elsewhere = door("hello")
    elsewhere.made.press()
    elsewhere.edited()
    await elsewhere.arrives()
    expect(elsewhere.send).not.toHaveBeenCalled()
    const again = door("hello")
    again.made.press()
    again.type("hello there")
    again.made.press()
    await again.arrives()
    expect(again.send).toHaveBeenCalledTimes(1)
    one.made.press()
    expect(one.send).toHaveBeenCalledTimes(1)
  })

  it("[NAMEDSECRET-003|test|sent-before-the-check] goes from a chat that was left, but never with a key", async () => {
    const plain = door("hello")
    plain.made.press()
    plain.made.leave()
    await plain.arrives()
    expect(plain.send).toHaveBeenCalledTimes(1)
    const keyed = door(`use ${key}`)
    keyed.made.press()
    keyed.made.leave()
    await keyed.arrives()
    expect(keyed.at()).toBe("closed")
    expect(keyed.send).not.toHaveBeenCalled()
    expect(keyed.text()).toBe(`use ${key}`)
  })

  it("[NAMEDSECRET-013|test|opens-when-typed] opens the vault list for an @vault typed meanwhile", async () => {
    const typed = door("use ")
    for (const text of ["use @", "use @v", "use @vault"]) typed.type(text)
    await typed.arrives()
    expect(typed.at()).toBe("picking")
    const found = door("use @vault")
    await found.arrives()
    expect(found.at()).toBe("closed")
    const again = door("use @vault")
    for (const text of ["use @vaul", "use @vault"]) again.type(text)
    await again.arrives()
    expect(again.at()).toBe("picking")
    const wroteOn = door("use ")
    for (const text of ["use @vault", "use @vault or", "use @vault or not"])
      wroteOn.type(text)
    await wroteOn.arrives()
    expect(wroteOn.at()).toBe("closed")
  })

  it("[NAMEDSECRET-003|test|the-check-does-not-load] keeps the message and says so", async () => {
    const one = door("hello")
    await one.breaks()
    expect(one.at()).toBe("shut")
    one.made.press()
    await one.breaks()
    expect(one.at()).toBe("failed")
    expect(one.send).not.toHaveBeenCalled()
    expect(one.text()).toBe("hello")
    one.type("hello again")
    expect(one.at()).toBe("shut")
  })
})
