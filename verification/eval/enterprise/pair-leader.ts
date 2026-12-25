import assert from "node:assert/strict"
import type { AgentHandle, Lease, PersonClient, World } from "../src/index.ts"
import { LEASE_RECORD, waitFor } from "../src/index.ts"
import { newChat, sendText } from "../src/client-steps.ts"

export type Replica = {
  readonly slot: string
  readonly process: string
  readonly role: string
  readonly serving: boolean
}

export type Leader = {
  readonly slot: string
  readonly process: string
  readonly epoch: number
}

type Standing = {
  readonly lease: Lease | undefined
  readonly replicas: readonly Replica[]
}

const replicas = async (world: World) =>
  (await world.records.read<Replica>("pair.replicas")).map((row) => row.value)

export const lease = async (world: World) =>
  (await world.records.read<Lease>(LEASE_RECORD)).at(0)?.value

const standing = async (world: World): Promise<Standing> => ({
  lease: await lease(world),
  replicas: await replicas(world),
})

function leading(now: Standing): Leader | undefined {
  const held = now.lease
  if (held === undefined || !held.held || held.slot === null) return undefined
  const believers = now.replicas.filter((each) => each.role === "leader" && each.serving)
  const holder = believers.find((each) => each.slot === held.slot)
  if (believers.length !== 1 || holder === undefined) return undefined
  return { slot: holder.slot, process: holder.process, epoch: held.epoch }
}

export async function leader(
  world: World,
  abort: AbortSignal,
  after?: Leader,
): Promise<Leader> {
  const read = await waitFor(
    () => standing(world),
    (now) => {
      const found = leading(now)
      return (
        found !== undefined &&
        (after === undefined || (found.slot !== after.slot && found.epoch > after.epoch))
      )
    },
    abort,
    after === undefined
      ? "the lease to be held by the one serving replica that says it leads"
      : `the other replica to hold the lease above epoch ${after.epoch}`,
  )
  const found = leading(read)
  assert.ok(found)
  return found
}

export async function standingBy(world: World, abort: AbortSignal, slot: string) {
  await waitFor(
    () => standing(world),
    (now) =>
      now.lease?.slot !== slot &&
      now.replicas.some(
        (each) => each.slot === slot && each.role === "standby" && each.serving,
      ),
    abort,
    `replica ${slot} to stand by while the other holds the lease`,
  )
}

export async function roleOf(world: World, slot: string): Promise<string | undefined> {
  return (await replicas(world)).find((each) => each.slot === slot)?.role
}

export async function lastMessage(client: PersonClient, conversationId: string) {
  return (await client.sessions.get({ sessionId: conversationId })).messages.at(-1)
}

export function sentPrompt(frame: unknown): string[] {
  if (typeof frame !== "object" || frame === null) return []
  const call = frame as { method?: unknown; params?: { prompt?: unknown } }
  if (call.method !== "session/prompt" || !Array.isArray(call.params?.prompt)) return []
  return call.params.prompt.flatMap((part: unknown) =>
    typeof part === "object" &&
    part !== null &&
    (part as { type?: unknown }).type === "text" &&
    typeof (part as { text?: unknown }).text === "string"
      ? [(part as { text: string }).text]
      : [],
  )
}

export async function handedOver(agent: AgentHandle, abort: AbortSignal, text: string) {
  await waitFor(
    async () => (await agent.frames()).flatMap((frame) => sentPrompt(frame.frame)),
    (prompts) => prompts.includes(text),
    abort,
    `the agent to be handed "${text}"`,
  )
}

export const holdTurn = (ms: number) => ({
  steps: [{ do: "text", chunks: ["working"] }, { do: "pause", ms }, { do: "end" }],
})

export function firstClose(client: PersonClient, abort: AbortSignal): Promise<number> {
  return new Promise((resolve, reject) => {
    const stop = () => {
      off()
      reject(new Error("stopped waiting for the client's connection to close"))
    }
    const off = client.onConnectionStateChange((state) => {
      if (state.status === "connected") return
      off()
      abort.removeEventListener("abort", stop)
      const error: unknown = state.error
      resolve(
        typeof error === "object" && error !== null && "code" in error
          ? Number((error as { code: unknown }).code)
          : -1,
      )
    })
    if (abort.aborted) stop()
    else abort.addEventListener("abort", stop, { once: true })
  })
}

export async function echo(
  client: PersonClient,
  abort: AbortSignal,
  text: string,
): Promise<string> {
  const { sessionId: conversationId } = await newChat(client, { agent: "codex" })
  await sendText(client, conversationId, text)
  await waitFor(
    () => lastMessage(client, conversationId),
    (message) => message?.userText === text && message.status === "completed",
    abort,
    `the turn "${text}" to complete`,
  )
  return conversationId
}
