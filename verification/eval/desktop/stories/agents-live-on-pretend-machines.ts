import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { makeRepository, WORKS_ON_A_NEW_MACHINE } from "../../outside/agents.ts"
import { replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { openVault } from "../compute.ts"
import { connectBoat, outsideFor } from "../outside.ts"

const BOX_MS = 120_000
const MADE_UP_KEY = "sk-local-0123456789-abcdef-0123456789"
const NO_WAIT = { most: null, startSeconds: 0, stopSeconds: 0 }

const codeOf = (error: unknown) => (error as { readonly code?: string }).code

export default story(
  {
    rule: "STANDIN-009",
    scenario: "agents-live-on-pretend-machines",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    makeRepository(join(world.gateway.directory, "workspace"))
    const outside = await outsideFor(
      world.server.directory,
      () => world.clock.wallNow(),
      false,
    )
    try {
      await world.server.restart({ env: { ...outside.environment.gateway } })
      const owner = await people.owner.client()
      await openVault(owner)
      const { machines } = owner
      const codex = world.agent("codex")
      const { conversationId } = await seedConversation(
        owner,
        (turn) => codex.queueTurn(turn),
        "codex",
        "a chat whose agent uses other machines",
        abort,
        "auto",
      )
      const agentAsks = async (prompt: string) => {
        await codex.queueTurn({ steps: WORKS_ON_A_NEW_MACHINE })
        await sendText(owner, conversationId, prompt)
        const { turn } = await waitForTurn(
          owner,
          conversationId,
          new Set(),
          prompt,
          abort,
          `${prompt} to complete`,
        )
        return replyText(turn)
      }
      const soon = () => AbortSignal.any([abort, AbortSignal.timeout(BOX_MS)])
      const box = { boxId: randomUUID(), name: "Studio", cloud: "boat" } as const
      const boxIs = (wanted: string) =>
        waitFor(
          () => machines.listBoxes(),
          ({ items }) => items[0]?.state === wanted,
          soon(),
          `the box to be ${wanted}`,
        )
      const machineIs = (wanted: string | undefined) =>
        waitFor(
          () => outside.machines(),
          (listed) => listed[0]?.state === wanted,
          soon(),
          `the machine to be ${wanted}`,
        )

      assert.equal(
        await machines.createBox(box).catch(codeOf),
        "box_provider_not_connected",
      )
      assert.match(await agentAsks("work elsewhere without a cloud"), /place_refused/)
      assert.deepEqual(await outside.machines(), [])
      await connectBoat(owner, abort)

      await outside.settings({ machines: { ...NO_WAIT, most: 0 } })
      const full = await machines.createBox(box).catch(codeOf)
      assert.equal(full, "box_no_funds")
      assert.deepEqual(await outside.machines(), [])

      await outside.settings({ machines: { ...NO_WAIT, startSeconds: 2 } })
      const asked = world.clock.wallNow()
      await machines.createBox(box)
      await boxIs("running")
      assert.ok(world.clock.wallNow() - asked >= 2000)
      const [{ id }] = await outside.machines()
      await machineIs("ready")

      await outside.stopMachine(id)
      await machineIs("stopped")
      await machines.wakeBox({ boxId: box.boxId })
      await machineIs("ready")
      await boxIs("running")

      await machines.deleteBox({ boxId: box.boxId })
      await machineIs(undefined)

      assert.match(await agentAsks("work elsewhere without a key"), /place_refused/)
      assert.deepEqual(await outside.machines(), [])
      await owner.agents.setAwayKey({ agent: "claude", key: MADE_UP_KEY })
      const said = await agentAsks("work elsewhere")
      const { threadId } = JSON.parse(said.slice(said.indexOf("{")))
      assert.equal(typeof threadId, "string", said)
      await machineIs("ready")
      const { turn } = await waitForTurn(
        owner,
        threadId,
        new Set(),
        "Say where you are",
        soon(),
        "the agent on the machine to answer",
      )
      assert.match(replyText(turn), /Mock reply/)
    } finally {
      await outside.close()
    }
  },
)
