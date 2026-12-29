import { describe, expect, it } from "vitest"
import type { AccountKeyChange, AccountKeyStanding } from "../../model/account-key"
import { partContract, refusalFrom } from "../../testing/part-contract"
import { standInWorld, testNow } from "../../testing/stand-in-world"
import {
  askLasts,
  inMemoryAccountKey,
  sampleNumber,
  sampleRecoveryCode,
} from "./in-memory-account-key"

const locked: AccountKeyStanding = { kind: "locked", version: 1, devices: ["Mac mini"] }
const open = (requests: number): Extract<AccountKeyStanding, { kind: "open" }> => ({
  kind: "open",
  servers: "only_me",
  requests: Array.from({ length: requests }, (_, index) => ({
    requestId: `request-${index}`,
    name: "A new laptop",
    number: sampleNumber,
    at: testNow,
    until: testNow + askLasts,
  })),
})

partContract("the account key stand-in", () => {
  const world = standInWorld()
  const part = inMemoryAccountKey(locked, world.ports)
  return {
    ...world,
    part,
    read: part.standing,
    change: { kind: "ask_devices" },
    other: { kind: "stop_asking" },
    changeElsewhere: () => part.change("elsewhere-1", { kind: "ask_devices" }),
  }
})

describe("the account key stand-in", () => {
  it("[CLOUDUI-011|test|recovery-code] opens with the recovery code and no other", async () => {
    const key = inMemoryAccountKey(locked, standInWorld().ports)
    const wrong = key.change("press-1", { kind: "use_recovery_code", code: "nope" })
    expect(await refusalFrom(wrong)).toEqual({ kind: "wrong_code" })
    expect(await key.standing()).toEqual(locked)
    await key.change("press-2", {
      kind: "use_recovery_code",
      code: ` ${sampleRecoveryCode.toLowerCase()} `,
    })
    expect((await key.standing()).kind).toBe("open")
  })

  it("[CLOUDUI-011|test|approve-number] approves only the number both computers show", async () => {
    const key = inMemoryAccountKey(open(2), standInWorld().ports)
    const wrong = key.change("press-1", {
      kind: "approve",
      requestId: "request-0",
      number: "0000",
    })
    expect(await refusalFrom(wrong)).toEqual({ kind: "wrong_code" })
    await key.change("press-2", {
      kind: "approve",
      requestId: "request-0",
      number: sampleNumber,
    })
    await key.change("press-3", { kind: "turn_away", requestId: "request-1" })
    expect(await key.standing()).toEqual(open(0))
  })

  it("[CLOUDUI-011|test|request-expired] a request that ran out cannot be approved", async () => {
    let now = testNow
    const { ports } = standInWorld()
    const key = inMemoryAccountKey(open(1), { ...ports, now: () => now })
    now = testNow + askLasts
    const late = key.change("press-1", {
      kind: "approve",
      requestId: "request-0",
      number: sampleNumber,
    })
    expect(await refusalFrom(late)).toEqual({ kind: "gone" })
    expect(await key.standing()).toEqual(open(0))
  })

  it("[CLOUDUI-011|test|request-ends] who may approve a request is told when it ends", async () => {
    let now = testNow
    const { ports, passTime } = standInWorld()
    const key = inMemoryAccountKey(open(1), { ...ports, now: () => now })
    let heard = 0
    key.follow(() => (heard += 1))
    now = testNow + askLasts
    passTime()
    expect(heard).toBe(1)
    expect(await key.standing()).toEqual(open(0))
  })

  it("[CLOUDUI-011|test|asking] a new computer waits for the number, confirms it and is let in", async () => {
    const { ports, passTime } = standInWorld()
    const key = inMemoryAccountKey(locked, ports)
    let heard = 0
    key.follow(() => (heard += 1))
    await key.change("press-1", { kind: "ask_devices" })
    const asked = await key.standing()
    if (asked.kind !== "waiting") throw new Error("It is not waiting")
    expect(asked.number).toBeUndefined()
    const { requestId } = asked
    const confirm = { kind: "confirm", requestId, number: sampleNumber } as const
    expect(await refusalFrom(key.change("press-2", confirm))).toEqual({
      kind: "wrong_code",
    })
    passTime()
    expect(heard).toBeGreaterThan(1)
    expect(await key.standing()).toMatchObject({ number: sampleNumber, confirmed: false })
    passTime()
    expect((await key.standing()).kind).toBe("waiting")
    await key.change("press-3", confirm)
    expect(await key.standing()).toMatchObject({ confirmed: true })
    passTime()
    expect(await key.standing()).toEqual(open(0))
  })

  it("[CLOUDUI-011|test|asking-expired] a computer that waited too long is locked again and told", async () => {
    let now = testNow
    const { ports, passTime } = standInWorld()
    const key = inMemoryAccountKey(locked, { ...ports, now: () => now })
    await key.change("press-1", { kind: "ask_devices" })
    let heard = 0
    key.follow(() => (heard += 1))
    now = testNow + askLasts
    passTime()
    expect(heard).toBeGreaterThan(0)
    expect(await key.standing()).toEqual(locked)
  })

  it("[CLOUDUI-011|test|servers] servers unlock only after the person lets them", async () => {
    const key = inMemoryAccountKey(open(0), standInWorld().ports)
    await key.change("press-1", { kind: "let_servers_unlock", understood: true })
    expect(await key.standing()).toMatchObject({ servers: "servers" })
    await key.change("press-2", { kind: "stop_servers" })
    expect(await key.standing()).toMatchObject({ servers: "changing" })
  })

  it("[CLOUDUI-011|test|create] a key is made once, and only beside a recovery code", async () => {
    const none: AccountKeyStanding = { kind: "none" }
    const bare = inMemoryAccountKey(none, standInWorld().ports, () => false)
    expect(await refusalFrom(bare.change("press-1", { kind: "create" }))).toEqual({
      kind: "recovery_code_missing",
    })
    const key = inMemoryAccountKey(none, standInWorld().ports)
    await key.change("press-1", { kind: "create" })
    expect(await key.standing()).toEqual(open(0))
    expect(await refusalFrom(key.change("press-2", { kind: "create" }))).toEqual({
      kind: "not_allowed",
    })
  })

  it("[CLOUDUI-011|test|replaced] a replaced key waits for a yes to that key, or for the code", async () => {
    const replaced: AccountKeyStanding = { kind: "replaced", version: 3 }
    const key = inMemoryAccountKey(replaced, standInWorld().ports)
    const refused = async (change: AccountKeyChange) =>
      (await refusalFrom(key.change("press-1", change))).kind
    expect(await refused({ kind: "accept_replaced", version: 2 })).toBe("unavailable")
    expect(await refused({ kind: "stop_servers" })).toBe("changed_since")
    await key.change("press-2", { kind: "accept_replaced", version: 3 })
    expect(await key.standing()).toEqual(open(0))
    const taken = inMemoryAccountKey(replaced, standInWorld().ports)
    await taken.change("press-1", { kind: "use_recovery_code", code: sampleRecoveryCode })
    expect(await taken.standing()).toEqual(open(0))
  })

  it("[CLOUDUI-011|test|new-code] a new code is put in place with the old one, or without it", async () => {
    const waits: AccountKeyStanding = { ...open(0), codeWaits: true }
    const key = inMemoryAccountKey(waits, standInWorld().ports)
    const wrong = key.change("press-1", { kind: "replace_code", old: { typed: "no" } })
    expect(await refusalFrom(wrong)).toEqual({ kind: "wrong_code" })
    expect(await key.standing()).toEqual(waits)
    await key.change("press-2", {
      kind: "replace_code",
      old: { typed: sampleRecoveryCode },
    })
    expect(await key.standing()).toEqual(open(0))
    const without = inMemoryAccountKey(waits, standInWorld().ports)
    await without.change("press-1", { kind: "replace_code", old: "lost" })
    expect(await without.standing()).toEqual(open(0))
  })
})
