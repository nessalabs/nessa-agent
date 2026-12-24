import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { ISSUE_UPDATE_BYTES, sendAndSettle, waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ILEAD-004",
    scenario: "hand-off-moves-untaken-comments",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const oldLead = randomUUID()
      const nextLead = randomUUID()
      const seen = new Map<string, Set<string>>()
      for (const [id, label] of [
        [oldLead, "old lead"],
        [nextLead, "new lead"],
      ] as const) {
        await newChat(client, { conversationId: id, agent: LEAD_AGENT })
        const settled = await sendAndSettle(
          client,
          id,
          `Prepare ${label}`,
          new Set(),
          abort,
        )
        seen.set(id, new Set(settled.view.messages.map((each) => each.executionId)))
      }

      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Comments racing hand-off",
          leadThreadId: oldLead,
        })
      ).issue
      const briefView = await waitForBrief(client, oldLead, created, abort)
      seen.set(oldLead, new Set(briefView.messages.map((each) => each.executionId)))

      const markers = ["ic-race-0", "ic-race-1", "ic-race-2"]
      const bodies = markers.map((marker, index) =>
        index === 0
          ? `${marker} ${"c".repeat(ISSUE_UPDATE_BYTES - marker.length - 1)}`
          : `${marker} from the person`,
      )
      const notesOf = async (id: string) =>
        (await client.calls.sessions.get({ conversationId: id })).notes ?? []
      const markerOf = (text: string) =>
        markers.find((marker) => text.includes(`${marker} `))

      await agent.queueTurn({
        steps: [
          { do: "pause", ms: 400 },
          { do: "text", chunks: ["Issue notes read."] },
          { do: "end" },
        ],
      })
      const holdingPrompt = "Hold turn during hand-off race"
      const [handed, , ...commented] = await Promise.allSettled([
        client.calls.issues
          .setLead({
            issue: created.issueId,
            version: created.version,
            threadId: nextLead,
          })
          .then(({ issue }) => issue),
        sendText(client, oldLead, holdingPrompt),
        ...bodies.map((body) =>
          client.calls.issues.addComment({ issue: created.issueId, body }),
        ),
      ])
      assert.equal(handed.status, "fulfilled", "hand-off in race was refused")
      for (const result of commented)
        assert.equal(result.status, "fulfilled", "comment in race was refused")

      await waitFor(
        () => client.calls.sessions.get({ conversationId: oldLead }),
        (view) =>
          view.messages.some(
            (each) =>
              each.userText === holdingPrompt &&
              (each.status === "completed" ||
                each.status === "failed" ||
                each.status === "cancelled"),
          ),
        abort,
        "old lead holding turn to finish",
      )

      await waitFor(
        async () => {
          const [inOld, inNext] = await Promise.all([notesOf(oldLead), notesOf(nextLead)])
          return { inOld, inNext }
        },
        ({ inOld, inNext }) =>
          markers.every(
            (marker) =>
              inOld.some(
                (note) =>
                  markerOf(note.text) === marker && note.deliveryState === "assigned",
              ) ||
              inNext.some(
                (note) =>
                  markerOf(note.text) === marker &&
                  (note.deliveryState === "assigned" || note.deliveryState === "pending"),
              ),
          ),
        abort,
        "comments to settle in old or new lead",
      )

      for (let turn = 0; turn < 3; turn += 1) {
        const waiting = (await notesOf(nextLead)).some(
          (note) => markerOf(note.text) !== undefined && note.deliveryState === "pending",
        )
        if (!waiting) break
        const nextSeen = seen.get(nextLead) ?? new Set<string>()
        const taken = await sendAndSettle(
          client,
          nextLead,
          `New lead take notes ${turn}`,
          nextSeen,
          abort,
        )
        seen.set(nextLead, new Set(taken.view.messages.map((each) => each.executionId)))
      }

      const [inOld, inNext] = await Promise.all([notesOf(oldLead), notesOf(nextLead)])
      for (const marker of markers) {
        const all = [...inOld, ...inNext].filter((note) => markerOf(note.text) === marker)
        const taken = all.filter((note) => note.deliveryState === "assigned")
        assert.equal(
          taken.length,
          1,
          `comment ${marker} taken ${taken.length} times: ${JSON.stringify(all.map((n) => [n.deliveryState, n.retiredReason]))}`,
        )
        assert.ok(
          !all.some((note) => note.deliveryState === "pending"),
          `comment ${marker} still pending`,
        )
      }
      for (const note of inOld) {
        if (markerOf(note.text) === undefined) continue
        assert.ok(
          note.deliveryState === "assigned" ||
            (note.deliveryState === "retired" && note.retiredReason === "withdrawn"),
          `old lead note is ${note.deliveryState}/${note.retiredReason}`,
        )
      }
    })
  },
)
