import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, seededRandom, story, waitFor } from "../../src/index.ts"
import { ownerConnection } from "../../issues/client.ts"

const FIRST_CHATS = 4
const STEPS = 12
const RECONNECT = { maxAttempts: 60 }

export default story(
  {
    rule: "FOLLOW-030",
    scenario: "the-list-across-cuts-and-restarts",
    needs: ["world.local", "agent.mock", "fault.kill", "fault.proxy"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  ({ world, agents, seed, abort }) => {
    const { clientUrl, ...direct } = world.gateway!
    return ownerConnection(
      { ...direct, url: clientUrl },
      "follow-list",
      (client) =>
        ownerConnection(
          direct,
          "change-list",
          async (other) => {
            const random = seededRandom(seed)
            const { heldConversationList } = await import("@nessa/client/internal")
            const held = heldConversationList()
            const states: string[] = []
            const kept = randomUUID()
            const chats: ReturnType<typeof randomUUID>[] = []
            const archived = new Set<string>()
            let starts = 0
            let shown: ReturnType<typeof held.rows> = []

            const say = async (id: ReturnType<typeof randomUUID>, words: string) => {
              await sendText(other, id, words)
              archived.delete(id)
            }
            const start = async (id: ReturnType<typeof randomUUID>) => {
              await other.sessions.create({
                sessionId: id,
                agent: agents.codex.kind,
              })
              await say(id, `Chat ${chats.length}`)
            }
            const changes = {
              start: async () => {
                const id = randomUUID()
                chats.push(id)
                await start(id)
              },
              say: () => say(random.pick(chats), "More"),
              rename: () =>
                other.sessions.rename({
                  sessionId: random.pick(chats),
                  title: `Named ${random.int(1000)}`,
                }),
              archive: async () => {
                const id = random.pick(chats)
                await other.sessions.archive({ sessionId: id })
                archived.add(id)
              },
              unarchive: async () => {
                const id = random.pick(chats)
                await other.sessions.unarchive({ sessionId: id })
                archived.delete(id)
              },
            }
            const change = () => random.pick(Object.values(changes))()
            await start(kept)
            for (let chat = 0; chat < FIRST_CHATS; chat++) await changes.start()

            const stopping = new AbortController()
            const following = (async () => {
              const { signal } = stopping
              const onState = (state: string) => states.push(state)
              const follow = client.sessions.followList({}, { signal, onState })
              for await (const step of follow) {
                held.take(step)
                if (step.start) starts += 1
                if (step.more) continue
                shown = held.rows()
                assert.ok(
                  shown.some(({ sessionId: conversationId }) => conversationId === kept),
                  "a chat nobody touches never leaves the list",
                )
              }
            })()
            const settles = async (what: string) => {
              const listed = async () => {
                const { items: conversations } = await other.sessions.list({})
                return {
                  listed: conversations.map(
                    ({ sessionId: conversationId, title, updatedAtMs, running }) => ({
                      conversationId,
                      title,
                      updatedAtMs,
                      running,
                    }),
                  ),
                  told: shown.map(
                    ({ sessionId: conversationId, title, updatedAtMs, running }) => ({
                      conversationId,
                      title,
                      updatedAtMs,
                      running,
                    }),
                  ),
                }
              }
              await Promise.race([
                following,
                waitFor(
                  listed,
                  ({ listed, told }) => {
                    try {
                      assert.deepEqual(told, listed)
                      return listed.every(({ running }) => !running)
                    } catch {
                      return false
                    }
                  },
                  abort,
                  what,
                ),
              ])
              const ids = new Set(
                shown.map(({ sessionId: conversationId }) => String(conversationId)),
              )
              for (const id of chats) assert.equal(ids.has(id), !archived.has(id))
            }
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
            await settles("the first list")
            const plan = [faults.cut, faults.stall, faults.restart]
            for (let step = 0; step < STEPS; step++) {
              await change()
              await (plan[step] ?? random.pick(Object.values(faults)))()
              if (random.int(2) === 0) await settles(`the list after step ${step}`)
            }
            await settles("the list at the end")
            await waitFor(
              async () => states.at(-1),
              (state) => state === "live",
              abort,
              "the list to be followed again after the last cut",
            )
            assert.equal(starts, 1, "it goes on after cuts and restarts")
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
