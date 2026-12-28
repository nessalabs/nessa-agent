import { agentsDescribe, type ClientGroups } from "@nessa/client/internal"
import {
  agentChoice,
  agentChoices,
  learnAgents,
  supersedes,
  windowAgents,
  type AgentDescriptions,
  type DescribedStamp,
} from "../model/onboarding"
import type { AgentId, AgentReadiness, AgentReadinessReport } from "../model/onboarding"
import type { AgentReadinessAnswer, AgentReadinessSource } from "../application/ports"

export function learnAgentsFrom(
  follow: (listener: (client: DescribingClient) => void) => () => void,
  listed: (listener: (stamp: DescribedStamp) => void) => () => void,
  after: (ms: number, run: () => void) => () => void,
  agents: AgentDescriptions = windowAgents,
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
      (wanted !== undefined && wanted !== answeredFor && !agents.atOrAfter(wanted)))
  const read = () => {
    const client = current
    if (stopped || !client || reading || cancelRetry || !owed()) return
    reading = true
    const askedFor = wanted
    void Promise.resolve()
      .then(() => client.agents.listDetails())
      .then(
        (answer) => {
          reading = false
          if (stopped || client !== current) return read()
          failures = 0
          agents.learn(answer)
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

export interface DescribingClient {
  readonly agents: Pick<ClientGroups["agents"], "listDetails">
}

const AGENTS_PATH = "/onboarding/agents"

const DESCRIBED_PATH = "/onboarding/described"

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

function scheduleReadinessDeadline(elapsed: () => void): () => void {
  const timer = setTimeout(elapsed, 10_000)
  return () => clearTimeout(timer)
}

export function httpAgentReadiness({
  baseUrl,
  fetch = globalThis.fetch,
  scheduleDeadline = scheduleReadinessDeadline,
}: {
  baseUrl: string | (() => Promise<string>)
  fetch?: typeof globalThis.fetch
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
        return await Promise.race([reading, timedOut])
      } finally {
        settled = true
        cancelDeadline()
      }
    },
  }
}

export interface ReadinessRefreshClient {
  readonly agents: { listRuntimes(): Promise<unknown> }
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
          held.agents.listRuntimes().catch(() => undefined),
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
