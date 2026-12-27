import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor, World } from "../../src/index.ts"
import { replyText, waitForTurn } from "../../turns/turns.ts"
import { PretendInvitations } from "../pretend-invitations.ts"
import { walkThroughSignIn } from "../sign-in-answer.ts"

const HANDED_MS = 150_000
const FIRST = "Begin with Ana."
const THERE = "Go on with Ben."
const LAST = "Go on with Ana again."

const needs = ["world.local", "agent.mock", "agent.mock.claude"] as const
const shape = {
  gateway: gateway.local(),
  agents: { codex: mock.codex(), claude: mock.claude() },
}

async function computerOf(
  world: Pick<World, "server" | "person" | "agent">,
  config: string,
  abort: AbortSignal,
) {
  await world.server.restart({
    env: { NESSA_CLOUD_APP: config, ANTHROPIC_API_KEY: "made-up" },
  })
  const client = await world.person("owner").app()
  await client.account.createVault({ passphrase: "eval pass phrase" })
  const { signIn } = await client.cloud.signIn()
  assert.ok(signIn?.url !== undefined)
  await walkThroughSignIn(signIn.url)
  await waitFor(
    () => client.cloud.getStatus(),
    ({ state }) => state === "connected",
    abort,
    "the pretend Nessa Cloud to be connected",
  )
  const { code } = await client.account.createVaultRecoveryCode()
  await client.account.confirmVaultRecoveryCode({ code })
  await client.cloud.createAccountKey({}, { requestId: "make" })
  const claude = world.agent("claude")
  const says = async (sessionId: string, text: string, reply: string) => {
    await claude.queueTurn({ steps: [{ do: "text", chunks: [reply] }, { do: "end" }] })
    await sendText(client, sessionId, text)
    const waited = await waitForTurn(client, sessionId, new Set(), text, abort, text)
    assert.match(replyText(waited.turn), new RegExp(reply))
  }
  const textsOf = async (sessionId: string) => {
    const { messages } = await client.sessions.get({ sessionId })
    return messages.map(({ userText }) => userText)
  }
  const stands = (sessionId: string, stage: string | undefined) =>
    waitFor(
      async () => (await client.machines.listHandovers()).items,
      (items) => items.find((one) => one.sessionId === sessionId)?.stage === stage,
      AbortSignal.any([abort, AbortSignal.timeout(HANDED_MS)]),
      `the chat to be ${stage ?? "back"}`,
    )
  return { client, says, stands, textsOf }
}

export default story(
  {
    rule: "HANDOVER-010",
    scenario: "a-chat-to-a-person-and-back",
    needs: [...needs],
    world: shape,
  },
  async ({ world, abort }) => {
    const theirs = await World.start({ needs: [...needs], ...shape })
    const cloud = new PretendInvitations()
    const accounts = [
      await cloud.person("ana", world.server.directory),
      await cloud.person("ben", theirs.server.directory),
    ] as const
    try {
      const [ana, ben] = await Promise.all([
        computerOf(world, accounts[0].config, abort),
        computerOf(theirs, accounts[1].config, abort),
      ])
      const { items: agents } = await ana.client.agents.list()
      const model = agents.find(({ agent }) => agent === "claude")?.defaultModel
      assert.ok(model)
      const { project } = await ana.client.projects.create({
        name: "Trip",
        agent: "claude",
        model,
        coordinator: false,
      })
      const sessionId = crypto.randomUUID()
      await ana.client.sessions.create({
        sessionId,
        agent: "claude",
        projectId: project.projectId,
      })
      await ana.says(sessionId, FIRST, "Ana's first answer")

      const nobody = await ana.client.machines.startHandover({
        sessionId,
        username: "cyd",
      })
      assert.deepEqual(
        [nobody.handover, nobody.stays],
        [null, "nobody on Nessa is called cyd"],
      )
      const asked = await ana.client.machines.startHandover({
        sessionId,
        username: "ben",
      })
      assert.equal(asked.stays, null)
      assert.equal(asked.handover?.stage, "asked")
      await assert.rejects(sendText(ana.client, sessionId, "Not here."))

      const { items } = await waitFor(
        () => ben.client.machines.listHandoverAsks(),
        (asks) => asks.items.length === 1,
        AbortSignal.any([abort, AbortSignal.timeout(HANDED_MS)]),
        "Ben to be asked",
      )
      const [ask] = items
      assert.equal(ask.username, "ana")
      for (const text of [FIRST, "Ana's first answer", ask.title ?? FIRST])
        assert.ok(!cloud.stored.includes(text), "Nessa Cloud can read the chat")

      const taken = await ben.client.machines.acceptHandover({
        invitationId: ask.invitationId,
        projectId: null,
      })
      assert.equal(taken.stays, null)
      assert.equal(taken.handover?.stage, "here")
      const there = taken.handover.sessionId
      assert.notEqual(there, sessionId)
      assert.deepEqual(await ben.textsOf(there), [FIRST])
      await ben.says(there, THERE, "Ben's answer")
      await ana.stands(sessionId, "theirs")

      const back = await ben.client.machines.endHandover({
        sessionId: there,
        wish: "hand_back",
      })
      assert.equal(back.stays, null)
      await assert.rejects(sendText(ben.client, there, "Not here any more."))
      await ana.stands(sessionId, undefined)
      await ben.stands(there, "over")
      assert.deepEqual(await ana.textsOf(sessionId), [FIRST, THERE])
      await ana.says(sessionId, LAST, "Ana's last answer")
      assert.deepEqual(await ben.textsOf(there), [FIRST, THERE])
    } finally {
      await Promise.all(accounts.map(({ close }) => close()))
      const { verdict, problems } = await theirs.stop()
      assert.equal(verdict, "pass", problems.join("\n"))
    }
  },
)
