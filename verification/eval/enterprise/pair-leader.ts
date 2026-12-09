import assert from "node:assert/strict"
import type { PersonClient, World } from "../src/index.ts"
import { waitFor } from "../src/index.ts"

export type Replica = {
  readonly slot: string
  readonly role: string
  readonly epoch: number | null
  readonly serving: boolean
}

const replicas = async (world: World) =>
  (await world.records.read<Replica>("pair.replicas")).map((row) => row.value)

export const processOf = (replica: Replica) => `replica-${replica.slot}`

export async function leader(
  world: World,
  abort: AbortSignal,
  after?: Replica,
): Promise<Replica> {
  const read = await waitFor(
    () => replicas(world),
    (now) => {
      const leading = now.filter((each) => each.role === "leader" && each.serving)
      if (leading.length !== 1 || leading[0].epoch === null) return false
      return (
        after === undefined ||
        (leading[0].slot !== after.slot && leading[0].epoch > (after.epoch ?? 0))
      )
    },
    abort,
    after === undefined
      ? "one replica to lead at a known epoch"
      : `the other replica to lead above epoch ${after.epoch}`,
  )
  const found = read.find((each) => each.role === "leader" && each.serving)
  assert.ok(found)
  return found
}

export async function standingBy(world: World, abort: AbortSignal, slot: string) {
  await waitFor(
    () => replicas(world),
    (now) =>
      now.some((each) => each.slot === slot && each.role === "standby" && each.serving),
    abort,
    `replica ${slot} to stand by`,
  )
}

export async function lastMessage(client: PersonClient, conversationId: string) {
  return (await client.conversation.read(conversationId)).messages.at(-1)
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

export async function stopped(world: World, abort: AbortSignal, slot: string) {
  await waitFor(
    () => replicas(world),
    (now) =>
      now.some((each) => each.slot === slot && each.role === "stopping" && !each.serving),
    abort,
    `replica ${slot} to say it stops and stop serving`,
  )
}

export const holdTurn = (ms: number) => ({
  steps: [{ do: "text", chunks: ["working"] }, { do: "pause", ms }, { do: "end" }],
})

export function firstClose(client: PersonClient): Promise<number> {
  return new Promise((resolve) => {
    const off = client.onConnectionStateChange((state) => {
      if (state.status === "connected") return
      off()
      const error: unknown = state.error
      resolve(
        typeof error === "object" && error !== null && "code" in error
          ? Number((error as { code: unknown }).code)
          : -1,
      )
    })
  })
}

export async function echo(
  client: PersonClient,
  abort: AbortSignal,
  text: string,
): Promise<string> {
  const { conversationId } = await client.conversation.create({ agent: "codex" })
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  await waitFor(
    () => lastMessage(client, conversationId),
    (message) => message?.userText === text && message.status === "completed",
    abort,
    `the turn "${text}" to complete`,
  )
  return conversationId
}

export async function roleOf(world: World, slot: string): Promise<string | undefined> {
  return (await replicas(world)).find((each) => each.slot === slot)?.role
}
