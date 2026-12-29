import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  AccountKeyErrorCode,
  NessaRpcError,
  type AccountApproval,
  type AccountDevice,
  type AccountKeyStatus,
} from "@nessa/client/internal"
import { answeringClient, losing } from "@nessa/client/testing"
import type { AccountKeyChange } from "../../model/account-key"
import { mayHaveHappened, refusalOf } from "../../model/refusal"
import { askedPollMs, gatewayAccountKey, pageShown, quietPollMs } from "./account-key"

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

const ready: AccountKeyStatus = { state: "ready", serverAccess: false }
const approval = (approvalId: string): AccountApproval => ({
  approvalId,
  deviceName: "MacBook Air",
  kind: "computer",
  number: "418207",
  askedAtMs: 1,
  expiresAtMs: 2,
})

function pageAt<T>(pages: readonly T[][], cursor: string | undefined) {
  const at = Number(cursor ?? 0)
  return {
    rows: pages[at] ?? [],
    ...(at + 1 < pages.length ? { next: String(at + 1) } : {}),
  }
}

function gateway(first: AccountKeyStatus) {
  const world = {
    status: async () => first,
    pages: [[]] as AccountApproval[][],
    numberPending: false,
    devices: [[]] as AccountDevice[][],
    refusal: undefined as Error | undefined,
    visible: true,
    reads: 0,
  }
  const sent: unknown[] = []
  const takes = (method: string) => (params: { requestId: string }) => {
    sent.push([method, params])
    if (world.refusal) throw world.refusal
    return { requestId: params.requestId, status: first }
  }
  const { calls } = answeringClient({
    "accountKey.getStatus": async () => {
      world.reads += 1
      if (world.refusal) throw world.refusal
      return world.status()
    },
    "accountKey.listApprovals": ({ after: cursor }) => {
      const { rows, ...next } = pageAt(world.pages, cursor)
      return {
        items: rows,
        ...next,
        ...(world.numberPending ? { numberPending: true } : {}),
      }
    },
    "accountKey.listDevices": ({ after: cursor }) => {
      if (world.refusal) throw world.refusal
      const { rows, ...next } = pageAt(world.devices, cursor)
      return { items: rows, ...next }
    },
    "accountKey.create": takes("create"),
    "accountKey.requestApproval": takes("requestApproval"),
    "accountKey.confirmRequest": takes("confirmRequest"),
    "accountKey.cancelRequest": takes("cancelRequest"),
    "accountKey.approve": takes("approve"),
    "accountKey.deny": takes("deny"),
    "accountKey.recover": takes("recover"),
    "accountKey.startOver": takes("startOver"),
    "accountKey.acceptReplaced": takes("acceptReplaced"),
    "accountKey.replaceCode": takes("replaceCode"),
    "accountKey.removeDevice": takes("removeDevice"),
    "accountKey.signOutDevice": takes("signOutDevice"),
    "accountKey.setServerAccess": takes("setServerAccess"),
    "accountKey.setNessaHelp": takes("setNessaHelp"),
    "accountKey.recoverWithNessa": takes("recoverWithNessa"),
  })
  const comesBack = new Set<() => void>()
  const source = gatewayAccountKey({
    connected: async () => calls,
    returns: [
      (changed) => {
        comesBack.add(changed)
        return () => comesBack.delete(changed)
      },
    ],
    visible: () => world.visible,
    after: (ms, run) => {
      const timer = setTimeout(run, ms)
      return () => clearTimeout(timer)
    },
  })
  const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms)
  return {
    world,
    sent,
    source,
    pass,
    returns: async () => {
      for (const tell of [...comesBack]) tell()
      await pass(0)
    },
  }
}
const refusal = (code: string, runId?: string) =>
  new NessaRpcError(code, code, undefined, runId)
const refused = async (asked: Promise<unknown>) =>
  refusalOf(await asked.catch((error: unknown) => error))

describe("the account key through the gateway", () => {
  it.each<[AccountKeyStatus, unknown]>([
    [{ state: "none", serverAccess: false }, { kind: "none" }],
    [
      { state: "missing", serverAccess: false, version: 1 },
      { kind: "locked", version: 1, devices: [] },
    ],
    [
      {
        state: "waiting",
        version: 1,
        serverAccess: false,
        request: { approvalId: "a", number: "418207", confirmed: true, expiresAtMs: 9 },
      },
      {
        kind: "waiting",
        version: 1,
        requestId: "a",
        devices: [],
        number: "418207",
        confirmed: true,
        until: 9,
      },
    ],
    [ready, { kind: "open", servers: "only_me", requests: [] }],
    [
      { state: "ready", serverAccess: true },
      { kind: "open", servers: "servers", requests: [] },
    ],
    [
      { state: "changing", serverAccess: false },
      { kind: "open", servers: "changing", requests: [] },
    ],
    [
      { state: "changing", serverAccess: true },
      { kind: "open", servers: "servers", requests: [] },
    ],
    [
      { state: "none", serverAccess: false, nessaHelps: false },
      { kind: "none", nessaHelps: false },
    ],
    [
      { state: "missing", serverAccess: false, version: 1, nessaHelps: true },
      { kind: "locked", version: 1, devices: [], nessaHelps: true },
    ],
    [
      { ...ready, nessaHelps: true },
      { kind: "open", servers: "only_me", requests: [], nessaHelps: true },
    ],
    [
      { ...ready, newCodeWaiting: true },
      { kind: "open", servers: "only_me", requests: [], codeWaits: true },
    ],
    [
      { state: "replaced", serverAccess: false, version: 3 },
      { kind: "replaced", version: 3 },
    ],
  ])("[ACCOUNTKEY-008|test|every-state] reads %o", async (status, standing) => {
    expect(await gateway(status).source.standing()).toEqual(standing)
  })

  it("[ACCOUNTKEY-008|test|every-page] reads every computer that asks, each once", async () => {
    const { world, source } = gateway(ready)
    world.pages = [
      [approval("a"), approval("b")],
      [approval("b"), approval("c")],
    ]
    expect(await source.standing()).toMatchObject({
      requests: [
        { requestId: "a", name: "MacBook Air", number: "418207", at: 1, until: 2 },
        { requestId: "b" },
        { requestId: "c" },
      ],
    })
  })

  it("[ACCOUNTKEY-008|test|every-page] reads every computer that has the key, each once", async () => {
    const { world, source } = gateway(ready)
    const id = (letter: string) => `device_${letter.repeat(32)}`
    const device = (deviceId: string, more: Partial<AccountDevice> = {}) => ({
      deviceId,
      name: "Mac mini",
      kind: "computer" as const,
      thisDevice: false,
      opens: true,
      signedIn: true,
      ...more,
    })
    world.devices = [
      [device(id("a")), device(id("b"), { kind: "browser", opens: false })],
      [
        device(id("b"), { kind: "browser", opens: false }),
        device(id("c"), { thisDevice: true, letInByNessaAtMs: 5 }),
      ],
    ]
    const shown = { name: "Mac mini", opens: true, signedIn: true }
    expect(await source.devices()).toEqual([
      { ...shown, deviceId: id("a"), kind: "computer", here: false },
      { ...shown, deviceId: id("b"), kind: "browser", here: false, opens: false },
      { ...shown, deviceId: id("c"), kind: "computer", here: true, nessaLetInAt: 5 },
    ])
    world.refusal = refusal("account_key_missing")
    expect(await refused(source.devices())).toEqual({ kind: "changed_since" })
  })

  it.each<[AccountKeyChange, unknown]>([
    [
      { kind: "remove_device", deviceId: "a", code: "7KQM" },
      ["removeDevice", { requestId: "id", deviceId: "a", code: "7KQM" }],
    ],
    [
      { kind: "sign_out_device", deviceId: "a" },
      ["signOutDevice", { requestId: "id", deviceId: "a" }],
    ],
    [{ kind: "create" }, ["create", { requestId: "id" }]],
    [
      { kind: "create", nessaHelps: true },
      ["create", { requestId: "id", nessaHelps: true }],
    ],
    [
      { kind: "let_nessa_help", understood: true },
      ["setNessaHelp", { requestId: "id", on: true, confirmed: true }],
    ],
    [
      { kind: "stop_nessa_help" },
      ["setNessaHelp", { requestId: "id", on: false, confirmed: false }],
    ],
    [{ kind: "open_with_nessa" }, ["recoverWithNessa", { requestId: "id" }]],
    [{ kind: "ask_devices" }, ["requestApproval", { requestId: "id" }]],
    [
      { kind: "confirm", requestId: "a", number: "1" },
      ["confirmRequest", { requestId: "id", approvalId: "a", number: "1" }],
    ],
    [{ kind: "stop_asking" }, ["cancelRequest", { requestId: "id" }]],
    [
      { kind: "use_recovery_code", code: "sample" },
      ["recover", { requestId: "id", recoveryCode: "sample" }],
    ],
    [
      { kind: "start_over", version: 2, understood: true },
      ["startOver", { requestId: "id", version: 2, confirmed: true }],
    ],
    [
      { kind: "accept_replaced", version: 3 },
      ["acceptReplaced", { requestId: "id", version: 3 }],
    ],
    [
      { kind: "replace_code", old: { typed: "sample" } },
      ["replaceCode", { requestId: "id", code: "sample" }],
    ],
    [{ kind: "replace_code", old: "lost" }, ["replaceCode", { requestId: "id" }]],
    [
      { kind: "approve", requestId: "a", number: "1" },
      ["approve", { requestId: "id", approvalId: "a", number: "1" }],
    ],
    [
      { kind: "turn_away", requestId: "a" },
      ["deny", { requestId: "id", approvalId: "a" }],
    ],
    [
      { kind: "let_servers_unlock", understood: true },
      ["setServerAccess", { requestId: "id", on: true, confirmed: true }],
    ],
    [
      { kind: "stop_servers" },
      ["setServerAccess", { requestId: "id", on: false, confirmed: false }],
    ],
  ])("[ACCOUNTKEY-008|test|every-change] sends %o", async (change, call) => {
    const { source, sent } = gateway(ready)
    await source.change("id", change)
    expect(sent).toEqual([call])
  })

  it("[ACCOUNTKEY-008|test|every-refusal] keeps apart what was refused and what may have happened", async () => {
    const { world, source } = gateway(ready)
    const maybe: string[] = []
    for (const code of Object.values(AccountKeyErrorCode)) {
      world.refusal = refusal(code)
      const said = await refused(source.change("id", { kind: "create" }))
      expect(said.kind).not.toBe("unanswered")
      if (mayHaveHappened(said)) maybe.push(code)
    }
    expect(maybe.sort()).toEqual([
      "audit_unavailable",
      "cloud_unreachable",
      "unavailable",
    ])
    world.refusal = refusal("invalid_request")
    for (const change of [
      { kind: "use_recovery_code", code: "7KQM" },
      { kind: "replace_code", old: { typed: "7KQM" } },
      { kind: "remove_device", deviceId: "a", code: "7KQM" },
    ] as const)
      expect(await refused(source.change("id", change))).toEqual({ kind: "wrong_code" })
    expect(await refused(source.standing())).toEqual({ kind: "malformed" })
    world.refusal = refusal("busy")
    expect(await refused(source.standing())).toEqual({ kind: "unavailable" })
    world.refusal = losing()
    expect(await refused(source.standing())).toEqual({ kind: "unanswered" })
  })

  it("[ACCOUNTKEY-009|test|a-computer-asks] tells of a computer that asks, and of nothing when nothing changed", async () => {
    const { world, source, pass } = gateway(ready)
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    await pass(3 * quietPollMs)
    expect(told).not.toHaveBeenCalled()
    world.pages = [[approval("a")]]
    await pass(quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    world.pages = [[]]
    await pass(askedPollMs)
    expect(told).toHaveBeenCalledTimes(2)
  })

  it("[ACCOUNTKEY-009|test|number-pending] looks often from the moment a computer asks, before its number is known", async () => {
    const { world, source, pass } = gateway(ready)
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    world.numberPending = true
    await pass(quietPollMs)
    expect(told).not.toHaveBeenCalled()
    world.numberPending = false
    world.pages = [[approval("a")]]
    await pass(askedPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    expect(await source.standing()).toMatchObject({ requests: [{ requestId: "a" }] })
    expect(world.reads).toBe(4)
  })

  it("[ACCOUNTKEY-009|test|asking-looks-often] looks often from the moment this computer asks", async () => {
    const { world, source, pass } = gateway({
      state: "missing",
      serverAccess: false,
      version: 1,
    })
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    const request = { approvalId: "a", confirmed: false, expiresAtMs: 9 }
    world.status = async () => ({
      state: "waiting",
      version: 1,
      serverAccess: false,
      request,
    })
    await source.standing()
    world.status = async () => ({
      state: "waiting",
      version: 1,
      serverAccess: false,
      request: { ...request, number: "418207" },
    })
    told.mockClear()
    await pass(askedPollMs)
    expect(told).toHaveBeenCalledTimes(1)
  })

  it("[ACCOUNTKEY-009|test|signed-out] tells once that the sign-in ended, and again when it is back", async () => {
    const { world, source, pass } = gateway(ready)
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    world.refusal = refusal("cloud_not_connected")
    await pass(3 * quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    world.refusal = undefined
    await pass(quietPollMs)
    expect(told).toHaveBeenCalledTimes(2)
  })

  it("[DEVRUN-008|test|same-outage-again] an outage keeps its run, and the same one in a later run is no news", async () => {
    const { world, source, pass } = gateway(ready)
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    world.refusal = refusal("cloud_unreachable", "R1")
    await pass(quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    world.refusal = refusal("cloud_unreachable", "R2")
    await pass(4 * quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    expect(await refused(source.standing())).toEqual({ kind: "unavailable", runId: "R2" })
  })

  it("[ACCOUNTKEY-009|test|hidden-window] rests while the window is hidden, looks when it returns, and stops with the last follower", async () => {
    const { world, source, pass, returns } = gateway(ready)
    const stops = [source.follow(() => {}), source.follow(() => {})]
    world.visible = false
    await pass(5 * quietPollMs)
    expect(world.reads).toBe(0)
    world.visible = true
    await returns()
    expect(world.reads).toBe(1)
    stops[0]?.()
    stops[0]?.()
    await pass(quietPollMs)
    expect(world.reads).toBe(2)
    stops[1]?.()
    await pass(5 * quietPollMs)
    await returns()
    expect(world.reads).toBe(2)
    expect(vi.getTimerCount()).toBe(0)
  })

  it("[ACCOUNTKEY-009|test|late-read] an earlier read that answers late gives the newer answer", async () => {
    const { world, source } = gateway(ready)
    const told = vi.fn()
    source.follow(told)
    let late = (_: AccountKeyStatus) => {}
    world.status = () => new Promise((resolve) => (late = resolve))
    const early = source.standing()
    await vi.advanceTimersByTimeAsync(0)
    world.status = async () => ({ state: "ready", serverAccess: true })
    const newer = await source.standing()
    late(ready)
    expect(await early).toEqual(newer)
    expect(told).not.toHaveBeenCalled()
  })

  it("[ACCOUNTKEY-009|test|keys-changed] tells soon that the keys were changed, and looks less while it lasts", async () => {
    const { world, source, pass } = gateway({ state: "changing", serverAccess: false })
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    await pass(askedPollMs * 7)
    expect(world.reads).toBe(4)
    await pass(quietPollMs * 10)
    expect(world.reads).toBeLessThanOrEqual(15)
    expect(told).not.toHaveBeenCalled()
    world.status = async () => ready
    await pass(quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
  })

  it("[ACCOUNTKEY-016|test|removed-elsewhere] an open list looks again though the key's state stays the same", async () => {
    const { world, source, pass, returns } = gateway(ready)
    const told = vi.fn()
    const quiet = vi.fn()
    const stopStanding = source.follow(quiet)
    const stop = source.followDevices(told)
    await source.standing()
    await pass(quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    world.visible = false
    await pass(2 * quietPollMs)
    expect(told).toHaveBeenCalledTimes(1)
    world.visible = true
    await returns()
    expect(told).toHaveBeenCalledTimes(2)
    expect(quiet).not.toHaveBeenCalled()
    stop()
    stopStanding()
    const reads = world.reads
    await pass(3 * quietPollMs)
    expect(told).toHaveBeenCalledTimes(2)
    expect(world.reads).toBe(reads)
  })

  it("[ACCOUNTKEY-009|test|failing-reads] keeps looking for the number after one failure, and less often while failing", async () => {
    const request = { approvalId: "a", confirmed: false, expiresAtMs: 9 }
    const { world, source, pass } = gateway({
      state: "waiting",
      version: 1,
      serverAccess: false,
      request,
    })
    const told = vi.fn()
    source.follow(told)
    await source.standing()
    world.refusal = refusal("cloud_unreachable")
    await pass(askedPollMs)
    world.refusal = undefined
    told.mockClear()
    await pass(askedPollMs * 2)
    expect(told).toHaveBeenCalledTimes(1)
    world.refusal = refusal("cloud_unreachable")
    await pass(3_600_000)
    const before = world.reads
    await pass(3_600_000)
    expect(world.reads - before).toBeLessThanOrEqual(12)
  })

  it("[ACCOUNTKEY-009|test|page-shown] looks when the page is shown again, and not when it is hidden", () => {
    const page = Object.assign(new EventTarget(), {
      visibilityState: "hidden" as DocumentVisibilityState,
    })
    const look = vi.fn()
    const stop = pageShown(page)(look)
    page.dispatchEvent(new Event("visibilitychange"))
    expect(look).not.toHaveBeenCalled()
    page.visibilityState = "visible"
    page.dispatchEvent(new Event("visibilitychange"))
    stop()
    page.dispatchEvent(new Event("visibilitychange"))
    expect(look).toHaveBeenCalledTimes(1)
  })
})
