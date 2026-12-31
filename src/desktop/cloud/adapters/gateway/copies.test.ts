import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { CopiesErrorCode, NessaRpcError, copiesBounds } from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { artifactRefKey, type ArtifactRef } from "../../model/artifact-ref"
import type { CopiesChange } from "../../model/copies"
import { CloudRefused } from "../../model/refusal"
import {
  partContract,
  refusalFrom,
  type PartWorld,
  type TestWeather,
} from "../../testing/part-contract"
import { standInWorld } from "../../testing/stand-in-world"
import { askedAgainMs, gatewayCopies, type CopiesCalls } from "./copies"
import { copiesWhenUsed } from "./copies-when-used"

const id = (index: number) => index.toString(16).padStart(32, "0")
const ref = (index: number, gatewayId = "local"): ArtifactRef => ({
  gatewayId,
  artifactId: id(index),
})
const laptop = `device_${id(1)}`
const text = `${"word ".repeat(20_000)}end`

interface Asked {
  readonly method: string
  readonly params: Record<string, unknown>
}

function scriptedGateway(count = 3) {
  const { ports, setWeather: standInWeather, passTime } = standInWorld()
  let weather: TestWeather = { kind: "fine" }
  let on = true
  let state = "up_to_date"
  const kept = new Set<string>()
  const awaited = new Set<string>()
  const done = new Map<string, string>()
  const asked: Asked[] = []
  const status = () => ({
    state: on ? state : "off",
    waiting: 0,
    copied: on ? count - kept.size : 0,
    onlyHere: kept.size,
    failed: 0,
    lastCopiedAtMs: 5,
  })
  const once = (params: Record<string, unknown>, run: () => void) => {
    const { requestId, ...wanted } = params
    const before = done.get(String(requestId))
    if (before !== undefined && before !== JSON.stringify(wanted))
      throw new NessaRpcError("request_reused", "No.")
    if (before === undefined) run()
    done.set(String(requestId), JSON.stringify(wanted))
    return { requestId, status: status() }
  }
  const pageOf = <Row>(rows: readonly Row[], cursor: unknown) => {
    const from = Number(cursor ?? 0)
    const next = from + 50
    return {
      items: rows.slice(from, next),
      ...(next < rows.length ? { next: String(next) } : {}),
    }
  }
  const answers: Record<string, (params: Record<string, unknown>) => unknown> = {
    "copies.getStatus": status,
    "copies.set": (params) => once(params, () => (on = params["on"] === true)),
    "copies.setArtifact": (params) =>
      once(params, () => {
        const artifactId = String(params["artifactId"])
        if (params["copy"] === true) kept.delete(artifactId)
        else kept.add(artifactId)
      }),
    "copies.listComputers": ({ after }) => {
      const all = Array.from({ length: 60 }, (_, index) => ({
        computerId: `device_${id(index + 1)}`,
        name: `Computer ${index}`,
        copies: index,
      }))
      const { items, ...rest } = pageOf(all, after)
      return { items, ...rest }
    },
    "copies.list": ({ after }) => {
      const all = Array.from({ length: count }, (_, index) => ({
        artifactId: id(index),
        name: `note-${index}.md`,
        mediaType: "text/markdown",
        kind: "document",
        size: text.length,
        version: 2,
        recordedAtMs: 3,
        copiedAtMs: 4,
      }))
      const { items, ...rest } = pageOf(all, after)
      return { items, unreadable: 0, ...rest }
    },
    "copies.find": ({ artifactIds }) => ({
      copies: (artifactIds as string[])
        .filter((each) => Number.parseInt(each, 16) < count)
        .map((artifactId) => ({
          artifactId,
          state: !on
            ? "off"
            : kept.has(artifactId)
              ? "only_here"
              : awaited.has(artifactId)
                ? "waiting"
                : "copied",
        })),
    }),
    "copies.read": ({ offset }) => ({
      data: btoa(text.slice(Number(offset), Number(offset) + 32_768)),
    }),
  }
  const request = async (method: string, given: object) => {
    const params = given as Record<string, unknown>
    asked.push({ method, params })
    if (weather.kind === "slow")
      await new Promise<void>((resolve) => void ports.after(1, resolve))
    if (weather.kind === "absent") throw refusing("cloud_not_set_up")
    const answer = answers[method]?.(params)
    if (weather.kind === "malformed") return { nonsense: true }
    if (weather.kind === "lost") throw losing()
    if (weather.kind === "outage") throw new NessaRpcError("cloud_unreachable", "No.")
    return answer
  }
  const { calls } = answeringClient(
    Object.fromEntries(
      Object.keys(answers).map((method) => [
        method,
        (params: object) => request(method, params),
      ]),
    ) as Answers,
  )
  const connect = async (): Promise<CopiesCalls> => {
    if (weather.kind === "offline") throw new Error("not connected")
    if (weather.kind === "refused") throw new CloudRefused(weather.refusal)
    return calls
  }
  return {
    asked,
    connect,
    after: ports.after,
    passTime,
    moves: (next: string) => (state = next),
    awaits: (artifactId: string) => void awaited.add(artifactId),
    request,
    setWeather: (next: TestWeather) => {
      weather = next
      standInWeather(next)
    },
  }
}

function copiesOf(gateway: ReturnType<typeof scriptedGateway>) {
  const { connect, after } = gateway
  return gatewayCopies({
    connected: connect,
    clientOf: connect,
    changes: [],
    after,
  })
}

partContract<CopiesChange>("the gateway's copies", (): PartWorld<CopiesChange> => {
  const gateway = scriptedGateway()
  const part = copiesOf(gateway)
  return {
    part,
    read: part.standing,
    change: { kind: "keep_one", artifact: ref(1), on: false },
    other: { kind: "keep_all", on: false },
    setWeather: gateway.setWeather,
    passTime: gateway.passTime,
    changeElsewhere: async () => {
      await gateway.request("copies.set", { requestId: "elsewhere", on: false })
    },
  }
})

describe("the gateway's copies", () => {
  it("[CLOUDUI-014|test|connection-loads-when-used] is loaded once by the first question, and then tells those who already followed", async () => {
    const gateway = scriptedGateway()
    const load = vi.fn(async () => copiesOf(gateway))
    const copies = copiesWhenUsed(load)
    const changed = vi.fn()
    copies.follow(changed)
    expect(load).not.toHaveBeenCalled()
    await Promise.all([copies.standing(), copies.statesOf([ref(0)])])
    expect(load).toHaveBeenCalledTimes(1)
    await copies.change("one", { kind: "keep_all", on: false })
    expect(changed).toHaveBeenCalledTimes(1)
  })

  it("[CLOUDUI-014|test|whole-lists] reads every computer, and asks for states as many at a time as the gateway takes", async () => {
    const gateway = scriptedGateway(150)
    const copies = copiesOf(gateway)
    expect((await copies.standing()).computers).toHaveLength(60)
    const refs = Array.from({ length: copiesBounds.foundAtOnce + 60 }, (_, index) =>
      ref(index),
    )
    const states = await copies.statesOf(refs)
    expect(states.size).toBe(150)
    expect(states.get(artifactRefKey(ref(149)))).toBe("copied")
    const batches = gateway.asked
      .filter(({ method }) => method === "copies.find")
      .map(({ params }) => (params["artifactIds"] as string[]).length)
    expect(batches).toEqual([copiesBounds.foundAtOnce, 60])
  })

  it("[CLOUDUI-014|test|each-on-its-own-computer] asks each artifact's own computer, and one without the cloud says off", async () => {
    const here = scriptedGateway()
    const there = scriptedGateway()
    const copies = gatewayCopies({
      connected: here.connect,
      clientOf: (gatewayId) => (gatewayId === "local" ? here : there).connect(),
      changes: [],
      after: here.after,
    })
    await copies.change("one", { kind: "keep_one", artifact: ref(0, "box"), on: false })
    const refs = [ref(0), ref(0, "box")]
    const states = async () => {
      const found = await copies.statesOf(refs)
      return refs.map((each) => found.get(artifactRefKey(each)))
    }
    expect(await states()).toEqual(["copied", "only_here"])
    there.setWeather({ kind: "absent" })
    expect(await states()).toEqual(["copied", "off"])
    there.setWeather({ kind: "offline" })
    expect(await refusalFrom(copies.statesOf(refs))).toEqual({ kind: "offline" })
  })

  it("[CLOUDUI-014|test|opened-in-pieces] opens a copy found on any page, whole", async () => {
    const gateway = scriptedGateway(120)
    const copies = copiesOf(gateway)
    const wanted = { computerId: laptop, artifactId: id(110), version: 2 }
    const { row, bytes } = await copies.open(wanted)
    expect(row).toMatchObject({ ...wanted, name: "note-110.md", kind: "document" })
    expect(new TextDecoder().decode(bytes)).toBe(text)
    const gone = copies.open({ ...wanted, version: 1 })
    expect(await refusalFrom(gone)).toEqual({ kind: "gone" })
  })

  describe("asking again", () => {
    beforeEach(() => void vi.useFakeTimers())
    afterEach(() => void vi.useRealTimers())
    const { moving, resting } = askedAgainMs
    const timed = () => {
      const gateway = scriptedGateway()
      const copies = gatewayCopies({
        connected: gateway.connect,
        clientOf: gateway.connect,
        changes: [],
        after: (ms, run) => {
          const timer = setTimeout(run, ms)
          return () => clearTimeout(timer)
        },
      })
      return { gateway, copies }
    }

    it("[CLOUDUI-014|test|asked-again] a wait that began at rest is cut short once copies move", async () => {
      const { gateway, copies } = timed()
      const changed = vi.fn()
      copies.follow(changed)
      gateway.moves("copying")
      await copies.standing()
      vi.advanceTimersByTime(moving - 1)
      await copies.standing()
      expect(changed).toHaveBeenCalledTimes(0)
      vi.advanceTimersByTime(1)
      expect(changed).toHaveBeenCalledTimes(1)
      gateway.moves("up_to_date")
      await copies.standing()
      vi.advanceTimersByTime(resting - 1)
      expect(changed).toHaveBeenCalledTimes(1)
      vi.advanceTimersByTime(1)
      expect(changed).toHaveBeenCalledTimes(2)
    })

    it("[CLOUDUI-014|test|asked-again] one screen's artifacts at rest don't slow another's that wait", async () => {
      const { gateway, copies } = timed()
      const changed = vi.fn()
      copies.follow(changed)
      gateway.awaits(id(1))
      await copies.statesOf([ref(1)])
      await copies.statesOf([ref(0)])
      vi.advanceTimersByTime(moving)
      expect(changed).toHaveBeenCalledTimes(1)
    })

    it("[CLOUDUI-014|test|asked-again] nothing is asked once the last screen has gone", async () => {
      const { gateway, copies } = timed()
      const first = vi.fn()
      const second = vi.fn()
      const leaveFirst = copies.follow(first)
      const leaveSecond = copies.follow(second)
      leaveFirst()
      vi.advanceTimersByTime(resting)
      expect([first, second].map(({ mock }) => mock.calls.length)).toEqual([0, 1])
      leaveSecond()
      gateway.moves("copying")
      await copies.standing()
      expect(vi.getTimerCount()).toBe(0)
    })
  })

  it.each([
    ["vault_locked", "locked"],
    ["cloud_not_connected", "signed_out"],
    ["cloud_not_set_up", "not_available"],
    ["not_copyable", "not_available"],
    ["copy_unreadable", "not_available"],
    ["copy_not_found", "gone"],
    ["computer_not_found", "gone"],
    ["artifact_not_found", "gone"],
    ["request_reused", "changed_since"],
    ["not_allowed", "not_your_account"],
    ["not_supported", "not_available"],
    ["invalid_request", "malformed"],
    ["busy", "unavailable"],
    ["unavailable", "unavailable"],
    ["a_code_from_later", "unanswered"],
  ])("[CLOUDUI-014|test|gateway-refusals] %s is %s", async (code, kind) => {
    const connect = async () =>
      answeringClient({
        "copies.getStatus": () => {
          throw new NessaRpcError(code, "No.", undefined, "R1")
        },
      }).calls
    const copies = gatewayCopies({
      connected: connect,
      clientOf: connect,
      changes: [],
      after: () => () => {},
    })
    expect(await refusalFrom(copies.standing())).toEqual(
      kind === "unavailable" ? { kind, runId: "R1" } : { kind },
    )
  })

  it("degrades a gateway that answers not_supported to off without failing other gateways", async () => {
    const here = scriptedGateway()
    const unsupported = async () =>
      answeringClient({
        "copies.find": () => {
          throw refusing("not_supported")
        },
      }).calls
    const copies = gatewayCopies({
      connected: here.connect,
      clientOf: (gatewayId) => (gatewayId === "local" ? here.connect() : unsupported()),
      changes: [],
      after: here.after,
    })
    const refs = [ref(0), ref(1, "box")]
    const found = await copies.statesOf(refs)
    expect(refs.map((each) => found.get(artifactRefKey(each)))).toEqual(["copied", "off"])
  })

  it("deduplicates repeated artifact ids per gateway before calling copies.find", async () => {
    const gateway = scriptedGateway()
    const copies = copiesOf(gateway)
    const found = await copies.statesOf([ref(0), ref(0), ref(1), ref(0)])
    expect(found.get(artifactRefKey(ref(0)))).toBe("copied")
    expect(found.get(artifactRefKey(ref(1)))).toBe("copied")
    const askedIds = gateway.asked
      .filter(({ method }) => method === "copies.find")
      .map(({ params }) => params["artifactIds"] as string[])
    expect(askedIds).toEqual([[id(0), id(1)]])
  })

  it("[CLOUDUI-014|test|gateway-refusals] every code the gateway has is told apart from a lost answer", async () => {
    for (const code of Object.values(CopiesErrorCode)) {
      const connect = async () =>
        answeringClient({
          "copies.getStatus": () => {
            throw refusing(code)
          },
        }).calls
      const copies = gatewayCopies({
        connected: connect,
        clientOf: connect,
        changes: [],
        after: () => () => {},
      })
      expect((await refusalFrom(copies.standing())).kind).not.toBe("unanswered")
    }
  })
})
