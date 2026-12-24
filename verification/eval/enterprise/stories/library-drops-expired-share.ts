import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { runTurn } from "../../desktop/artifacts.ts"
import { cardsShown, chooseFilter, openLibrary } from "../../desktop/pages/library.ts"
import { publish, writeFile } from "../../desktop/steps/artifacts.ts"
import { refusalCode } from "../group-turns.ts"
import { lookAgain } from "../share-window.ts"
import { newChat } from "../../src/client-steps.ts"

const SHARE_LASTS_MS = 20_000
const UI_TIMEOUT_MS = 45_000

export default story(
  {
    rule: "LIBRARY-023",
    scenario: "library-drops-expired-share",
    needs: [
      "world.local",
      "people.many",
      "people.window",
      "world.window.chromium",
      "agent.mock",
      "artifacts.list",
    ],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        sharer: person(),
        reader: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, abort }) => {
    const sharer = await people.sharer.client()
    const reader = await people.reader.client()
    const conversationId = randomUUID()
    await newChat(sharer, { sessionId: conversationId, agent: agents.codex.kind })
    await runTurn(
      sharer,
      world.agent("codex"),
      conversationId,
      "publish the brief",
      [writeFile("outputs/brief.md", "# Brief\n"), publish("outputs/brief.md")],
      "published",
      abort,
    )
    await sharer.sharing.setShare(
      {
        resource: { kind: "conversation", id: conversationId },
        subject: { kind: "person", id: people.reader.principalId },
        access: "read",
        endsAtMs: world.clock.wallNow() + SHARE_LASTS_MS,
      },
      { requestId: `${conversationId}-reader` },
    )

    const readerWindow = await people.reader.window("chromium")
    const { page } = readerWindow
    const limit = () => AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)])
    try {
      await advancedMode(page, abort)
      await closeSettings(page, abort)
      await openLibrary(page)
      await chooseFilter(page, "from", "Shared with me")
      await waitFor(
        async () => {
          const names = await cardsShown(page)
          if (!names.includes("brief.md")) await lookAgain(page)
          return names
        },
        (names) => names.length === 1 && names[0] === "brief.md",
        limit(),
        "the shared brief in the reader's Library",
      )

      await waitFor(
        () => refusalCode(reader.sessions.get({ sessionId: conversationId })),
        (status) => status !== "allowed",
        AbortSignal.any([abort, AbortSignal.timeout(SHARE_LASTS_MS + UI_TIMEOUT_MS)]),
        "the share to end",
      )
      await lookAgain(page)
      const after = await waitFor(
        async () => {
          await lookAgain(page)
          return cardsShown(page)
        },
        (names) => names.length === 0,
        limit(),
        "the brief to leave the Library once the share ended",
      )
      assert.deepEqual(after, [], "an ended share's artifact is not listed")
    } finally {
      await readerWindow.close()
    }
  },
)
