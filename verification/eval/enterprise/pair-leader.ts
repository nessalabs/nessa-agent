import assert from "node:assert/strict"
import type { PersonClient, World } from "../src/index.ts"
import { waitFor } from "../src/index.ts"

export type Replica = {
  readonly slot: string
  readonly role: string
  readonly epoch: number | null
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
      const leading = now.filter((each) => each.role === "leader")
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
  const found = read.find((each) => each.role === "leader")
  assert.ok(found)
  return found
}

export async function standingBy(world: World, abort: AbortSignal, slot: string) {
  await waitFor(
    () => replicas(world),
    (now) => now.some((each) => each.slot === slot && each.role === "standby"),
    abort,
    `replica ${slot} to stand by`,
  )
}

export async function lastMessage(client: PersonClient, conversationId: string) {
  return (await client.conversation.read(conversationId)).messages.at(-1)
}
