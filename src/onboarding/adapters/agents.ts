import { agentsDescribe, type AgentsDescribeResult } from "@nessa/client"
import {
  agentChoice,
  agentChoices,
  choicesFrom,
  describedAtOrAfter,
  learnAgents,
  supersedes,
  type DescribedStamp,
} from "../model/onboarding"
import type {
  AgentChoice,
  AgentId,
  AgentReadiness,
  AgentReadinessReport,
} from "../model/onboarding"
import type { AgentReadinessAnswer, AgentReadinessSource } from "../application/ports"

/**
 * Learn every agent a connected gateway describes, each time a client is
 * adopted. Every composition root feeds the registry through this one call,
 * so a window that never opens setup still knows its agents.
 */
export function learnAgentsFrom(
  follow: (listener: (client: DescribingClient) => void) => () => void,
  listed: (listener: (stamp: DescribedStamp) => void) => () => void,
  after: (ms: number, run: () => void) => () => void,
): () => void {
  let stopped = false
  let current: DescribingClient | undefined
  let learnedFrom: DescribingClient | undefined
  let wanted: DescribedStamp | undefined
  let answeredFor: DescribedStamp | undefined
  let reading = false
  let failures = 0
  let cancelRetry: (() => void) | undefined
  const owed = () =>
    current !== undefined &&
    (learnedFrom !== current ||
      (wanted !== undefined && wanted !== answeredFor && !describedAtOrAfter(wanted)))
  const read = () => {
    const client = current
    if (stopped || !client || reading || cancelRetry || !owed()) return
    reading = true
    const askedFor = wanted
    void Promise.resolve()
      .then(() => client.agents.describe())
      .then(
        (answer) => {
          reading = false
          if (stopped || client !== current) return read()
          failures = 0
          learnAgents(answer)
          learnedFrom = client
          answeredFor = askedFor
          read()
        },
        () => {
          reading = false
          if (stopped) return
          if (client !== current) return read()
          failures += 1
          cancelRetry = after(retryDelay(failures), () => {
            cancelRetry = undefined
            read()
          })
        },
      )
  }
  const stopClients = follow((client) => {
    current = client
    failures = 0
    cancelRetry?.()
    cancelRetry = undefined
    read()
  })
  const stopListed = listed((stamp) => {
    if (supersedes(wanted, stamp) && !sameStamp(wanted, stamp)) wanted = stamp
    read()
  })
  return () => {
    stopped = true
    cancelRetry?.()
    stopClients()
    stopListed()
  }
}

function sameStamp(held: DescribedStamp | undefined, next: DescribedStamp): boolean {
  return held?.gatewayEpoch === next.gatewayEpoch && held.snapshotId === next.snapshotId
}

export const neverListed = (): (() => void) => () => undefined

function retryDelay(failures: number): number {
  return Math.min(DESCRIBE_RETRY_MS * 2 ** (failures - 1), DESCRIBE_RETRY_MAX_MS)
}

const DESCRIBE_RETRY_MS = 1000
const DESCRIBE_RETRY_MAX_MS = 30_000

export async function agentsDescribedAt(
  connected: () => Promise<DescribingClient>,
): Promise<readonly AgentChoice[] | undefined> {
  try {
    return choicesFrom(await (await connected()).agents.describe())
  } catch {
    return undefined
  }
}

export interface DescribingClient {
  readonly agents: { describe(): Promise<AgentsDescribeResult> }
}

/** The gateway's pre-authentication surface, relative to wherever it answers. */
const AGENTS_PATH = "/onboarding/agents"

/** Where the same gateway describes every agent its build knows. */
const DESCRIBED_PATH = "/onboarding/described"

/** What the gateway says about one agent. Unknown states are not trusted.
 *
 * `not-supported` and `unknown` are deliberately not accepted here: the first
 * is a fact about Nessa's own listing and the second is the absence of an
 * answer. Neither is something a runtime gets to assert. */
const REPORTABLE = [
  "ready",
  "needs-authentication",
  "not-installed",
  "not-configured",
  "unverified",
]
function known(value: unknown): AgentReadiness | undefined {
  return typeof value === "string" && REPORTABLE.includes(value)
    ? (value as AgentReadiness)
    : undefined
}

/** Which agent the gateway is talking about, if it is one the gateway described.
 *
 * Read off the description rather than written out again, so adding an agent
 * there is what adds it here. The report is keyed by agent, and a key is a name only
 * if it is one of ours: left as any string the gateway sent, `id: "constructor"`
 * wrote a property onto the report that shadowed the one every object already
 * has, and `id: "__proto__"` was swallowed by the prototype setter instead of
 * being stored — so the report neither held what arrived nor said it had not. */
function listed(value: unknown): AgentId | undefined {
  return typeof value === "string" ? agentChoice(value)?.id : undefined
}

function readReport(body: unknown): AgentReadinessReport | undefined {
  const agents = (body as { agents?: unknown })?.agents
  if (!Array.isArray(agents)) return undefined
  const report: Partial<Record<AgentId, AgentReadiness>> = {}
  for (const entry of agents) {
    const id = listed((entry as { id?: unknown })?.id)
    const readiness = known((entry as { readiness?: unknown })?.readiness)
    if (id && readiness) report[id] = readiness
  }
  return report
}

// The server bounds its machine probe at five seconds; allow the same budget
// again for transport and JSON delivery. One timer covers the entire request.
function scheduleReadinessDeadline(elapsed: () => void): () => void {
  const timer = setTimeout(elapsed, 10_000)
  return () => clearTimeout(timer)
}

/**
 * Ask the gateway which agents could actually start here, over HTTP.
 *
 * This is the one thing setup asks before authenticating, because it is asked
 * *while* setting up — there is no session yet and nothing to authenticate
 * with. The gateway answers it unauthenticated for that reason.
 *
 * Where it answers is configuration, not a constant: `baseUrl` comes from the
 * environment seam so this file never reads `import.meta.env` and never has to
 * know a port number. An empty base means this page's own origin, which is how
 * a browser preview reaches the gateway through the dev server's proxy.
 *
 * Not getting an answer is reported as not getting an answer. A gateway that is
 * not running is a thing the person can fix, and saying "not available" about
 * the agent instead hid that from them.
 */

export function httpAgentReadiness({
  baseUrl,
  fetch = globalThis.fetch,
  scheduleDeadline = scheduleReadinessDeadline,
}: {
  /** Where the gateway answers, with no trailing slash. "" is this origin. */
  baseUrl: string | (() => Promise<string>)
  /** Injected for tests; the page's own `fetch` otherwise. */
  fetch?: typeof globalThis.fetch
  /** Timer seam: schedule the request deadline and return its cancellation. */
  scheduleDeadline?: (elapsed: () => void) => () => void
}): AgentReadinessSource {
  return {
    async read(): Promise<AgentReadinessAnswer> {
      const controller = new AbortController()
      let settled = false
      let cancelDeadline: () => void = () => undefined
      const timedOut = new Promise<AgentReadinessAnswer>((resolve) => {
        cancelDeadline = scheduleDeadline(() => {
          if (settled) return
          // Publish timeout before abort: body rejection is an unreadable
          // answer, whereas an expired request has no current answer to give.
          resolve({ ok: false, reason: "unreachable" })
          controller.abort()
        })
      })
      const reading = (async (): Promise<AgentReadinessAnswer> => {
        let response: Response
        try {
          const origin = typeof baseUrl === "string" ? baseUrl : await baseUrl()
          if (controller.signal.aborted) return { ok: false, reason: "unreachable" }
          const ask = (path: string) =>
            fetch(`${origin}${path}`, {
              headers: { accept: "application/json" },
              signal: controller.signal,
            })
          const readiness = ask(AGENTS_PATH)
          readiness.catch(() => undefined)
          if (agentChoices().length === 0)
            await ask(DESCRIBED_PATH)
              .then(async (answer) =>
                answer.ok ? learnAgents(agentsDescribe(await answer.json())) : undefined,
              )
              .catch(() => undefined)
          response = await readiness
        } catch {
          return { ok: false, reason: "unreachable" }
        }
        if (!response.ok) return { ok: false, reason: "unreachable" }
        let body: unknown
        try {
          body = await response.json()
        } catch {
          return { ok: false, reason: "unreadable" }
        }
        const agents = readReport(body)
        if (!agents) return { ok: false, reason: "unreadable" }
        return { ok: true, agents }
      })()
      try {
        // Abort asks a cooperative transport to stop. The race also bounds a
        // transport or body implementation that fails to settle after abort.
        return await Promise.race([reading, timedOut])
      } finally {
        settled = true
        cancelDeadline()
      }
    },
  }
}

export interface ReadinessRefreshClient {
  readonly agents: { runtimeStatus(): Promise<unknown> }
}

export function refreshedAgentReadiness(
  source: AgentReadinessSource,
  client: () => ReadinessRefreshClient | undefined,
  scheduleDeadline: (elapsed: () => void) => () => void = scheduleReadinessDeadline,
): AgentReadinessSource {
  return {
    async read(): Promise<AgentReadinessAnswer> {
      const held = client()
      if (held) {
        let cancel: () => void = () => undefined
        await Promise.race([
          held.agents.runtimeStatus().catch(() => undefined),
          new Promise<void>((resolve) => {
            cancel = scheduleDeadline(resolve)
          }),
        ])
        cancel()
      }
      return source.read()
    },
  }
}

/** Read the verified host-assigned endpoint; an absent publication is not a stage port. */
export function assignedAgentReadiness({
  endpoint,
  ...dependencies
}: {
  endpoint: () => Promise<string | undefined>
  fetch?: typeof globalThis.fetch
  scheduleDeadline?: (elapsed: () => void) => () => void
}): AgentReadinessSource {
  return httpAgentReadiness({
    ...dependencies,
    baseUrl: async () => {
      const assigned = await endpoint()
      if (!assigned) throw new Error("Gateway endpoint is unavailable")
      const url = new URL(assigned)
      if (url.protocol !== "ws:" && url.protocol !== "wss:")
        throw new Error("Gateway endpoint is not a WebSocket URL")
      url.protocol = url.protocol === "wss:" ? "https:" : "http:"
      return url.origin
    },
  })
}
