import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type {
  ConversationEvent,
  ConversationMessage,
  ConversationView,
  ConversationViewCursor,
} from "@nessa/client/internal"
import { gateway, mock, seededRandom, story, waitFor } from "../../src/index.ts"
import { ownerConnection } from "../../issues/client.ts"

const CHATS = 3
const STEPS = 12
const RECONNECT = { maxAttempts: 60 }

type ChatId = ReturnType<typeof randomUUID>

const assertEachTurnTold = (
  events: readonly ConversationEvent[],
  messages: readonly ConversationMessage[],
) => {
  const told = (ends: (event: ConversationEvent) => boolean) =>
    events.flatMap((event) => (ends(event) ? [event.executionId] : []))
  const said = messages.map(({ executionId }) => executionId)
  assert.ok(said.length > 0, "the chat has turns")
  assert.deepEqual(
    told(({ kind }) => kind === "turn.accepted"),
    said,
  )
  const cutOff = ({ kind, status }: ConversationEvent) =>
    kind === "state.changed" && status === "cancelled"
  const ended = told((event) => event.kind === "turn.ended" || cutOff(event))
  assert.deepEqual(new Set(ended), new Set(said))
  assert.equal(ended.length, said.length)
}

export default story(
  {
    rule: "FOLLOW-040",
    scenario: "chats-across-cuts-and-restarts",
    needs: ["world.local", "agent.mock", "fault.kill", "fault.proxy"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  ({ world, agents, seed, abort }) => {
    const { clientUrl, ...direct } = world.gateway!
    return ownerConnection(
      { ...direct, url: clientUrl },
      "follow-chats",
      (client) =>
        ownerConnection(
          direct,
          "change-chats",
          async (other) => {
            const random = seededRandom(seed)
            const chats = Array.from({ length: CHATS }, () => randomUUID())
            const states: string[] = []
            const views = new Map<ChatId, ConversationView>()
            const events = new Map<ChatId, ConversationEvent[]>(
              chats.map((id) => [id, []]),
            )
            let starts = 0
            let said = 0

            const say = async (id: ChatId) => {
              said += 1
              const turn = {
                steps: [
                  { do: "text", chunks: [`Part ${said}. `] },
                  { do: "pause", ms: random.int(400) },
                  { do: "text", chunks: ["The rest."] },
                  { do: "end" },
                ],
              }
              await agents.codex.queueTurn(turn).catch(() => "an earlier one still waits")
              await other.sessions.send({
                conversationId: id,
                executionId: randomUUID(),
                text: `Ask ${said}`,
                attachments: [],
                files: [],
              })
            }
            for (const id of chats) {
              await other.sessions.create({
                conversationId: id,
                agent: agents.codex.kind,
              })
              await say(id)
            }

            const stopping = new AbortController()
            const { signal } = stopping
            const onState = (state: string) => states.push(state)
            const followView = async (id: ChatId) => {
              let whole: ConversationViewCursor | undefined
              for await (const { changes, more } of client.sessions.followView(id, {
                signal,
                onState,
              })) {
                const last = changes.at(-1)
                if (!last) continue
                if (whole)
                  assert.ok(
                    last.cursor.incarnation === whole.incarnation &&
                      BigInt(last.cursor.position) >= BigInt(whole.position),
                    "a view never goes back",
                  )
                if (more) continue
                whole = last.cursor
                views.set(id, last.view)
              }
            }
            const followEvents = async (id: ChatId) => {
              const told = events.get(id)!
              const seen = new Set<string>()
              for await (const step of client.sessions.follow(id, {
                from: "first",
                signal,
              })) {
                if (step.start) starts += 1
                for (const event of step.changes) {
                  assert.ok(!seen.has(event.id), "no event is told twice")
                  seen.add(event.id)
                  told.push(event)
                }
              }
            }
            const following = Promise.all(
              chats.flatMap((id) => [followView(id), followEvents(id)]),
            )

            const savedEvents = async (id: ChatId) => {
              const saved: ConversationEvent[] = []
              for await (const { changes, more } of other.sessions.follow(id, {
                from: "first",
              })) {
                saved.push(...changes)
                if (!more) return saved
              }
              return saved
            }
            const settled = async (id: ChatId) => {
              const read = await other.sessions
                .get({ conversationId: id })
                .catch(() => undefined)
              const shown = views.get(id)
              if (!read || !shown) return false
              if (read.messages.some(({ status }) => status === "running")) return false
              try {
                assert.deepEqual(shown.messages, read.messages)
                assert.deepEqual(events.get(id), await savedEvents(id))
                assertEachTurnTold(events.get(id)!, read.messages)
                return true
              } catch {
                return false
              }
            }
            const settle = (what: string) =>
              Promise.race([
                following,
                waitFor(
                  async () => (await Promise.all(chats.map(settled))).every(Boolean),
                  Boolean,
                  abort,
                  what,
                ),
              ])
            const change = () => say(random.pick(chats))
            const faults = {
              cut: async () => {
                await world.faults.proxy.drop()
                await change()
                await world.faults.proxy.heal()
              },
              stall: async () => {
                await world.faults.proxy.stall()
                await change()
                await world.faults.proxy.heal()
              },
              restart: async () => {
                await world.faults.kill("gateway", "SIGKILL")
                await world.faults.restart("gateway")
                await waitFor(
                  () =>
                    other.sessions.list({}).then(
                      () => true,
                      () => false,
                    ),
                  (back) => back,
                  abort,
                  "the other client to come back",
                )
              },
              nothing: change,
            }
            await settle("the first views and events")
            const plan = [faults.cut, faults.stall, faults.restart]
            for (let step = 0; step < STEPS; step++) {
              await change()
              await (plan[step] ?? random.pick(Object.values(faults)))()
              if (random.int(2) === 0) await settle(`the chats after step ${step}`)
            }
            await settle("the chats at the end")
            assert.equal(starts, CHATS, "events go on after cuts and restarts")
            assert.ok(states.includes("waiting"), "a cut connection shows")
            stopping.abort()
            await following
          },
          RECONNECT,
        ),
      RECONNECT,
    )
  },
)
