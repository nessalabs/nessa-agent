import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openVault } from "../compute.ts"
import { connectBoat, outsideFor } from "../outside.ts"
import { seedConversation } from "../../turns/turns.ts"

const SHAPES = { boat: "small", modal: "cpu", lambda: "gpu_1x_a100" } as const
const KEYS = [
  { cloud: "modal", keyId: "ak-local", key: "as-local" },
  { cloud: "lambda", key: "local-lambda-key" },
] as const

const codeOf = (error: unknown) => (error as { readonly code?: string }).code

export default story(
  {
    rule: "STANDIN-008",
    scenario: "gateway-uses-the-outside-world",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const outside = await outsideFor(world.server.directory, () => world.clock.wallNow())
    await outside.settings({ machines: { most: 3, startSeconds: 0, stopSeconds: 0 } })
    try {
      await world.server.restart({ env: { ...outside.environment.gateway } })
      const owner = await people.owner.client()
      await openVault(owner)
      const { machines, issues, voice } = owner

      for (const account of KEYS) {
        const wrong = { ...account, key: "another-key" }
        assert.equal(
          await machines.connectComputeAccount(wrong).catch(codeOf),
          "compute_key_refused",
        )
        await machines.connectComputeAccount(account)
      }
      await connectBoat(owner, abort)

      for (const [cloud, shape] of Object.entries(SHAPES) as [
        keyof typeof SHAPES,
        string,
      ][]) {
        const ask = { cloud, group: "lab", size: 1, shape, seconds: 3600 }
        const { machines: made } = await machines.startComputeGroup(ask)
        assert.equal(made.length, 1, cloud)
        const ran = await waitFor(
          () =>
            machines
              .runComputeGroupScript({
                cloud,
                group: "lab",
                machine: 0,
                script: "echo from $(basename $PWD); exit 3",
                seconds: 30,
              })
              .catch(() => undefined),
          (answer) => answer !== undefined,
          abort,
          `a command on ${cloud}`,
        )
        const said = Buffer.from(ran?.stdout ?? "", "base64").toString()
        assert.deepEqual([ran?.code, said], [3, `from ${made[0]?.id}\n`], cloud)
      }
      const more = { group: "more", size: 1, seconds: 3600 }
      const full = {
        boat: "compute_quota",
        modal: "compute_quota",
        lambda: "compute_no_room",
      }
      for (const cloud of ["boat", "modal", "lambda"] as const)
        assert.equal(
          await machines
            .startComputeGroup({ ...more, cloud, shape: SHAPES[cloud] })
            .catch(codeOf),
          full[cloud],
        )
      for (const cloud of ["boat", "modal", "lambda"] as const)
        assert.equal(
          (await machines.stopComputeGroup({ cloud, group: "lab" })).stopped,
          1,
          cloud,
        )

      await issues.connectGithub()
      const approving = await waitFor(
        () => issues.getGithubStatus(),
        ({ state }) => state === "connecting",
        abort,
        "GitHub to ask for approval",
      )
      assert.equal(approving.state, "connecting")
      const github = outside.addressOf("github")
      await fetch(`${github}/login/device`, { method: "POST" })
      await waitFor(
        () => issues.getGithubStatus(),
        ({ state }) => state === "connected",
        abort,
        "GitHub to be connected",
      )

      const { conversationId } = await seedConversation(
        await people.owner.app(),
        (turn) => world.agent("codex").queueTurn(turn),
        "codex",
        "a chat somebody talks to",
        abort,
      )
      await voice.setKey({ key: "another-key" })
      assert.equal(
        await voice.startCall({ sessionId: conversationId }).catch(codeOf),
        "voice_key_rejected",
      )
      await voice.setKey({ key: "sk-local" })
      const { callUrl, clientSecret } = await voice.startCall({
        sessionId: conversationId,
      })
      const call = new WebSocket(`${callUrl}?secret=${clientSecret}`)
      const asked = new Promise<string>((done, fail) => {
        call.addEventListener("message", ({ data }) => {
          if (String(data).includes("function_call")) done(String(data))
        })
        call.addEventListener("error", () => fail(new Error("the call did not open")))
      })
      await waitFor(
        async () => outside.says("Fix the export button"),
        (calls) => calls === 1,
        abort,
        "the call to be open",
      )
      assert.match(await asked, /send_to_agent/)
      call.close()
    } finally {
      await outside.close()
    }
  },
)
