import { describe, expect, it } from "vitest"
import type { AccountKeyStanding } from "../../model/account-key"
import { partContract, refusalFrom } from "../../testing/part-contract"
import { standInWorld, testNow } from "../../testing/stand-in-world"
import {
  askLasts,
  inMemoryAccountKey,
  sampleNumber,
  sampleRecoveryCode,
} from "./in-memory-account-key"

const locked: AccountKeyStanding = { kind: "locked", devices: ["Mac mini"] }
const open = (requests: number): AccountKeyStanding => ({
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

  it("[CLOUDUI-011|test|servers] servers unlock only after the person lets them", async () => {
    const key = inMemoryAccountKey(open(0), standInWorld().ports)
    await key.change("press-1", { kind: "let_servers_unlock", understood: true })
    expect(await key.standing()).toMatchObject({ servers: "servers" })
    await key.change("press-2", { kind: "stop_servers" })
    expect(await key.standing()).toMatchObject({ servers: "changing" })
  })

  it("[CLOUDUI-011|test|create] a key is made once, and only beside a recovery code", async () => {
    const none: AccountKeyStanding = { kind: "none" }
    const bare = inMemoryAccountKey(none, standInWorld().ports, false)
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
})
