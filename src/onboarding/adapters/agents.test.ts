import type { AgentsDescribeResult } from "@nessa/client"
import { describe, expect, it, vi } from "vitest"
import described from "../../../protocol/defaults/agents-described.json"
import { describedAtOrAfter } from "../model/onboarding"
import { httpAgentReadiness, learnAgentsFrom } from "./agents"

function answering(body: unknown, init: { status?: number } = {}) {
  return vi.fn(async () =>
    Promise.resolve(
      new Response(JSON.stringify(body), {
        status: init.status ?? 200,
        headers: { "content-type": "application/json" },
      }),
    ),
  )
}

const READY = { agents: [{ id: "claude", readiness: "ready" }] }

describe("asking the gateway which agents can start", () => {
  it("asks where the environment says the gateway answers", async () => {
    const fetch = answering(READY)
    await httpAgentReadiness({ baseUrl: "http://127.0.0.1:7420", fetch }).read()
    expect(fetch).toHaveBeenCalledWith(
      "http://127.0.0.1:7420/onboarding/agents",
      expect.objectContaining({
        headers: { accept: "application/json" },
      }),
    )
  })

  it("asks this page's own origin when the base is empty", async () => {
    // A development server proxies the gateway onto it, so there is no port to
    // name and nothing here has to know one.
    const fetch = answering(READY)
    await httpAgentReadiness({ baseUrl: "", fetch }).read()
    expect(fetch).toHaveBeenCalledWith("/onboarding/agents", expect.anything())
  })

  it("reports what each runtime said", async () => {
    const fetch = answering({
      agents: [
        { id: "claude", readiness: "ready" },
        { id: "codex", readiness: "not-installed" },
      ],
    })
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: true,
      agents: { claude: "ready", codex: "not-installed" },
    })
  })

  it("carries an agent this gateway was not set up for as its own answer", async () => {
    // Not folded into "not installed". The agent may be sitting on the machine
    // already, and telling someone to install it is advice that cannot work
    // however many times they take it.
    const fetch = answering({
      agents: [
        { id: "claude", readiness: "ready" },
        { id: "codex", readiness: "not-configured" },
      ],
    })
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: true,
      agents: { claude: "ready", codex: "not-configured" },
    })
  })

  it("drops an entry whose readiness this build does not understand", async () => {
    // A newer gateway naming a state this build cannot act on is not a reason
    // to discard the states it can.
    const fetch = answering({
      agents: [
        { id: "claude", readiness: "ready" },
        { id: "codex", readiness: "quantum-entangled" },
        { readiness: "ready" },
        "nonsense",
      ],
    })
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: true,
      agents: { claude: "ready" },
    })
  })

  /**
   * The report is keyed by agent, and the gateway names the agents. Any string
   * it sent used to become a key: `constructor` wrote an own property over the
   * one every object already has, and `__proto__` went to the prototype setter
   * and was not stored at all — so the report neither held what arrived nor
   * said it had not. An id is a key only if it is an agent Nessa lists.
   */
  it("keys the report by the agents Nessa lists, not by whatever was sent", async () => {
    const fetch = answering({
      agents: [
        { id: "claude", readiness: "ready" },
        { id: "constructor", readiness: "ready" },
        { id: "__proto__", readiness: "ready" },
        { id: "toString", readiness: "not-installed" },
        { id: "gemini", readiness: "ready" },
      ],
    })
    const answer = await httpAgentReadiness({ baseUrl: "", fetch }).read()
    expect(answer).toEqual({ ok: true, agents: { claude: "ready" } })
    expect(Object.keys(answer.ok ? answer.agents : {})).toEqual(["claude"])
  })

  it("is an answer, not a failure, when no runtime can start anything", async () => {
    const fetch = answering({ agents: [] })
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: true,
      agents: {},
    })
  })

  it("reports a gateway that is not there as unreachable", async () => {
    // The failure the person can actually fix. Reporting it as "this agent is
    // unavailable" blamed Claude for Nessa's own server not running.
    const fetch = vi.fn(() => Promise.reject(new TypeError("Failed to fetch")))
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: false,
      reason: "unreachable",
    })
  })

  it.each([404, 500, 503])("reports a %d as unreachable", async (status) => {
    const fetch = answering({ agents: [] }, { status })
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: false,
      reason: "unreachable",
    })
  })

  it("reports a body that is not JSON as unreadable", async () => {
    const fetch = vi.fn(async () =>
      Promise.resolve(new Response("<html>gateway is confused</html>", { status: 200 })),
    )
    await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
      ok: false,
      reason: "unreadable",
    })
  })

  it.each([{ agents: "claude" }, { agents: null }, {}, [], 7])(
    "reports %j as unreadable",
    async (body) => {
      const fetch = answering(body)
      await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
        ok: false,
        reason: "unreadable",
      })
    },
  )

  it("never rejects, whatever the transport does", async () => {
    const fetch = vi.fn(() => {
      throw new Error("synchronous explosion")
    })
    await expect(
      httpAgentReadiness({ baseUrl: "", fetch }).read(),
    ).resolves.toHaveProperty("ok", false)
  })
})

describe("the readiness request deadline", () => {
  it.each(["fetch", "body"] as const)(
    "bounds a stalled %s, aborts transport and allows the next check",
    async (phase) => {
      vi.useFakeTimers()
      let release!: (value: unknown) => void
      const held = new Promise<unknown>((resolve) => {
        release = resolve
      })
      const fetch = vi.fn<typeof globalThis.fetch>()
      if (phase === "fetch") fetch.mockReturnValueOnce(held as Promise<Response>)
      else fetch.mockResolvedValueOnce({ ok: true, json: () => held } as Response)
      fetch.mockResolvedValue(new Response(JSON.stringify(READY)))
      const source = httpAgentReadiness({ baseUrl: "", fetch })
      let answer: unknown
      const pending = source.read().then((value) => {
        answer = value
      })
      try {
        await vi.advanceTimersByTimeAsync(10_000)
        expect(answer).toEqual({ ok: false, reason: "unreachable" })
        expect(fetch.mock.calls[0][1]?.signal?.aborted).toBe(true)
        await expect(source.read()).resolves.toEqual({
          ok: true,
          agents: { claude: "ready" },
        })
        expect(fetch).toHaveBeenCalledTimes(2)
      } finally {
        release(phase === "fetch" ? { ok: false } : { agents: [] })
        await pending
        vi.useRealTimers()
      }
    },
  )

  it("ignores a retired deadline delivered after the successful answer", async () => {
    let elapsed: () => void = () => undefined
    const cancel = vi.fn()
    const fetch = answering(READY)
    await httpAgentReadiness({
      baseUrl: "",
      fetch,
      scheduleDeadline: (callback) => {
        elapsed = callback
        return cancel
      },
    }).read()
    expect(cancel).toHaveBeenCalledOnce()
    elapsed()
    const signal = (
      fetch.mock.calls[0] as unknown as Parameters<typeof globalThis.fetch>
    )[1]?.signal
    expect(signal?.aborted).toBe(false)
  })

  it("cancels its deadline after an answer without aborting the completed request", async () => {
    vi.useFakeTimers()
    const fetch = answering(READY)
    try {
      await expect(httpAgentReadiness({ baseUrl: "", fetch }).read()).resolves.toEqual({
        ok: true,
        agents: { claude: "ready" },
      })
      const signal = (
        fetch.mock.calls[0] as unknown as Parameters<typeof globalThis.fetch>
      )[1]?.signal
      expect(signal).toBeInstanceOf(AbortSignal)
      expect(vi.getTimerCount()).toBe(0)
      await vi.advanceTimersByTimeAsync(10_000)
      expect(signal?.aborted).toBe(false)
    } finally {
      vi.useRealTimers()
    }
  })
})

describe("learning agent descriptions from the gateway", () => {
  const answer = (snapshotId: number) =>
    ({
      ...(described as AgentsDescribeResult),
      gatewayEpoch: "learn-from",
      snapshotId,
    }) satisfies AgentsDescribeResult

  it("reads the description again when a listing is newer than the one held", async () => {
    const snapshots = [5, 7]
    const describe = vi.fn(async () => answer(snapshots.shift() ?? 7))
    let listed: (stamp: { gatewayEpoch: string; snapshotId: number }) => void = () => {}
    const stop = learnAgentsFrom(
      (listener) => {
        listener({ agents: { describe } })
        return () => {}
      },
      (listener) => {
        listed = listener
        return () => {}
      },
    )
    await vi.waitFor(() =>
      expect(describedAtOrAfter({ gatewayEpoch: "learn-from", snapshotId: 5 })).toBe(
        true,
      ),
    )
    listed({ gatewayEpoch: "learn-from", snapshotId: 5 })
    expect(describe).toHaveBeenCalledTimes(1)
    listed({ gatewayEpoch: "learn-from", snapshotId: 7 })
    await vi.waitFor(() =>
      expect(describedAtOrAfter({ gatewayEpoch: "learn-from", snapshotId: 7 })).toBe(
        true,
      ),
    )
    expect(describe).toHaveBeenCalledTimes(2)
    stop()
  })
})
