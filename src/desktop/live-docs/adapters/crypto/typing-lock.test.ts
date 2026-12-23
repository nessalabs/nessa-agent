import { expect, it } from "vitest"
import { typingLock } from "./typing-lock"

const secret = (byte: number) => new Uint8Array(32).fill(byte)
const plain = new TextEncoder().encode("A secret plan")
const place = { scope: "gateway", stream: "trip" }

it("[DOCWIRE-009|test|nothing-readable-on-disk] seals typing so that only the same key opens it", async () => {
  const lock = await typingLock(secret(1))
  const sealed = await lock.seal(plain, place, "one")
  expect(new TextDecoder().decode(sealed)).not.toContain("secret")
  expect(await lock.seal(plain, place, "one")).not.toEqual(sealed)
  const again = await typingLock(secret(1))
  expect(again.key).toBe(lock.key)
  expect(await again.open(sealed, place, "one")).toEqual(plain)
  const other = await typingLock(secret(2))
  expect(other.key).not.toBe(lock.key)
  expect(await other.open(sealed, place, "one")).toBeUndefined()
})

it("[DOCWIRE-009|test|nothing-readable-on-disk] does not name the key by the key itself", async () => {
  expect((await typingLock(secret(1))).key).not.toContain("0101010101")
})

it("[DOCWIRE-009|test|moved-on-disk] opens nothing that was moved to another document or was changed", async () => {
  const lock = await typingLock(secret(1))
  const sealed = await lock.seal(plain, place, "one")
  expect(await lock.open(sealed, { ...place, stream: "other" }, "one")).toBeUndefined()
  expect(await lock.open(sealed, { ...place, scope: "other" }, "one")).toBeUndefined()
  expect(await lock.open(sealed, place, "two")).toBeUndefined()
  const changed = sealed.map((byte, at) => (at === 20 ? byte ^ 1 : byte))
  expect(await lock.open(changed, place, "one")).toBeUndefined()
  expect(await lock.open(new Uint8Array(), place, "one")).toBeUndefined()
})
