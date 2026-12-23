import { expect, it, vi } from "vitest"
import type { PersonKeyRequest } from "../../../../host"
import { hostPersonKeys } from "./person-keys"

const key = (byte: number) => new Uint8Array(32).fill(byte)

function keychain() {
  const held = new Map<string, string>()
  const asked: string[] = []
  const answer = async (request: PersonKeyRequest): Promise<unknown> => {
    asked.push(request.operation)
    if (request.operation === "read") return held.get(request.gateway) ?? null
    if (request.operation === "forget") return held.delete(request.gateway) && null
    held.set(request.gateway, request.key)
    return true
  }
  return { held, asked, answer }
}

const never = () => () => {}

it("[DOCAWAY-004|test|kept-in-the-keychain] reads the same key after a restart, one for each gateway", async () => {
  const { answer, asked } = keychain()
  const keys = hostPersonKeys(answer, never)
  expect(await keys.read("home")).toBeUndefined()
  expect(await keys.keep("home", key(1))).toBe(true)
  expect(await keys.keep("work", key(2))).toBe(true)
  const { length } = asked
  expect(await keys.keep("home", key(1))).toBe(true)
  expect(asked.length).toBe(length)
  const later = hostPersonKeys(answer, never)
  expect(await later.read("home")).toEqual(key(1))
  expect(await later.read("work")).toEqual(key(2))
  await later.forget("home")
  expect(await later.read("home")).toBeUndefined()
  expect(await hostPersonKeys(answer, never).read("home")).toBeUndefined()
})

it("[DOCAWAY-004|test|no-keychain] says nothing is kept when the host keeps nothing", async () => {
  const keys = hostPersonKeys(
    async ({ operation }) => (operation === "keep" ? false : null),
    never,
  )
  expect(await keys.keep("home", key(1))).toBe(false)
  expect(await keys.read("home")).toBeUndefined()
})

it("[DOCAWAY-004|test|keychain-refuses] does not hold a document up when the keychain never answers", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => {})
  const waits: (() => void)[] = []
  const keys = hostPersonKeys(
    () => new Promise(() => {}),
    (_, run) => {
      waits.push(run)
      return () => {}
    },
  )
  const read = keys.read("home")
  await vi.waitFor(() => expect(waits).toHaveLength(1))
  waits[0]?.()
  expect(await read).toBeUndefined()
  quiet.mockRestore()
})

it("[DOCAWAY-004|test|a-late-answer] forgets a key also when it was still being kept", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => {})
  const { answer, held } = keychain()
  const waits = new Set<() => void>()
  let allow = () => {}
  const asked = new Promise<void>((resolve) => (allow = resolve))
  const keys = hostPersonKeys(
    async (request) => {
      if (request.operation === "keep") await asked
      return answer(request)
    },
    (_, run) => {
      waits.add(run)
      return () => waits.delete(run)
    },
  )
  const kept = keys.keep("home", key(1))
  await Promise.resolve()
  waits.forEach((run) => run())
  expect(await kept).toBe(false)
  const forgotten = keys.forget("home")
  allow()
  await forgotten
  expect(held.size).toBe(0)
  expect(await keys.read("home")).toBeUndefined()
  quiet.mockRestore()
})
