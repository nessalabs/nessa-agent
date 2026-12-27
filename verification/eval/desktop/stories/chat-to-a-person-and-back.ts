import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor, World } from "../../src/index.ts"
import { replyText, waitForTurn } from "../../turns/turns.ts"
import { PretendInvitations } from "../pretend-invitations.ts"
import { walkThroughSignIn } from "../sign-in-answer.ts"

const HANDED_MS = 150_000
const FIRST = "Begin with Ana."
const THERE = "Go on with Bo."
const LAST = "Go on with Ana again."

const needs = ["world.local", "agent.mock"] as const
const shape = { gateway: gateway.local(), agents: { codex: mock.codex() } }

async function computerOf(
  world: Pick<World, "server" | "person" | "agent">,
  config: string,
  abort: AbortSignal,
) {
  await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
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
  const codex = world.agent("codex")
  const says = async (sessionId: string, text: string, reply: string) => {
    await codex.queueTurn({ steps: [{ do: "text", chunks: [reply] }, { do: "end" }] })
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
      await cloud.person("bo", theirs.server.directory),
    ] as const
    try {
      const [ana, bo] = await Promise.all([
        computerOf(world, accounts[0].config, abort),
        computerOf(theirs, accounts[1].config, abort),
      ])
      const { items: models } = await ana.client.agents.listModels({ agent: "codex" })
      const { project } = await ana.client.projects.create({
        name: "Trip",
        agent: "codex",
        model: models[0].id,
        coordinator: false,
      })
      const sessionId = crypto.randomUUID()
      await ana.client.sessions.create({ sessionId, agent: "codex",
        projectId: project.projectId,
      })
      await ana.says(sessionId, FIRST, "Ana's first answer")

      const nobody = await ana.client.machines.startHandover({
        sessionId,
        username: "cy",
      })
      assert.deepEqual(
        [nobody.handover, nobody.stays],
        [null, "nobody on Nessa is called cy"],
      )
      const asked = await ana.client.machines.startHandover({ sessionId, username: "bo" })
      assert.equal(asked.stays, null)
      assert.equal(asked.handover?.stage, "asked")
      await assert.rejects(sendText(ana.client, sessionId, "Not here."))

      const { items } = await waitFor(
        () => bo.client.machines.listHandoverAsks(),
        (asks) => asks.items.length === 1,
        AbortSignal.any([abort, AbortSignal.timeout(HANDED_MS)]),
        "Bo to be asked",
      )
      const [ask] = items
      assert.equal(ask.username, "ana")
      for (const text of [FIRST, "Ana's first answer", ask.title ?? FIRST])
        assert.ok(!cloud.stored.includes(text), "Nessa Cloud can read the chat")

      const taken = await bo.client.machines.acceptHandover({
        invitationId: ask.invitationId,
        projectId: null,
      })
      assert.equal(taken.stays, null)
      assert.equal(taken.handover?.stage, "here")
      const there = taken.handover.sessionId
      assert.notEqual(there, sessionId)
      assert.deepEqual(await bo.textsOf(there), [FIRST])
      await bo.says(there, THERE, "Bo's answer")
      await ana.stands(sessionId, "theirs")

      const back = await bo.client.machines.endHandover({
        sessionId: there,
        wish: "hand_back",
      })
      assert.equal(back.stays, null)
      await assert.rejects(sendText(bo.client, there, "Not here any more."))
      await ana.stands(sessionId, undefined)
      await bo.stands(there, "over")
      assert.deepEqual(await ana.textsOf(sessionId), [FIRST, THERE])
      await ana.says(sessionId, LAST, "Ana's last answer")
      assert.deepEqual(await bo.textsOf(there), [FIRST, THERE])
    } finally {
      await Promise.all(accounts.map(({ close }) => close()))
      const { verdict, problems } = await theirs.stop()
      assert.equal(verdict, "pass", problems.join("\n"))
    }
  },
)
