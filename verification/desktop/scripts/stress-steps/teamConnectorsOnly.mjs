import { randomUUID } from "node:crypto"
import {
  PHRASES,
  SAID,
  TEAM_CONNECTOR_NAME,
} from "../../../../scripts/mcp-test-server/scenarios/enterprise/P2-5b.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { as, groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"
import { consentInBrowser } from "../lib/team-consent.mjs"

export const plan = {
  knob: "teamConnectorsOnly",
  default: 1,
  needs: ["teamOAuth"],
  what: "a team chat reaches its profile's connectors and nothing of its members': its turn calls the team connector and is answered for the account the admin signed in, never for the member; the stack's own MCP server, which every personal chat has, is not offered to it; a personal chat is not offered the team connector; and once the connector is detached from the profile while a turn runs, that turn's call on its open session is refused by connector.use before it reaches the provider, and the next turn reopens the agent without it",
  after: 312,
}

const TEAM_ACCOUNT = "team-admin@team.test"

const said = (turn) => (turn?.parts ?? []).map((part) => part.text ?? "").join("")

export default async function teamConnectorsOnlyStep(run, step, failures) {
  if (run.stack.agent === "opencode")
    throw new CannotRun("OpenCode refuses MCP tools and team profiles")
  const provider = run.stack.fixtures.teamOAuth
  const group = await groupWithPeople(run, step, "tc")
  const admin = group.admin
  let connectorId
  let attached = false
  const profileRevision = async () => (await admin.team.profiles()).revision
  try {
    const [member] = group.people
    const { revision } = await admin.team.connectors()
    const created = await admin.team.createConnector(revision, {
      ownerId: group.groupId,
      kind: "remote_mcp",
      name: TEAM_CONNECTOR_NAME,
      url: provider.resource,
    })
    connectorId = created.connectorId
    if (!(await consentInBrowser(run, admin, connectorId, TEAM_ACCOUNT, failures))) return
    const profileId = await group.profile()
    await admin.team.attachConnector(await profileRevision(), profileId, connectorId)
    attached = true

    const channel = await group.channel(member, "connectors")
    const conversationId = randomUUID()
    await member.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
      channelId: channel.channelId,
    })
    await group.bind(member, conversationId)
    const asMember = as(run, member)
    const ask = async (phrase, extra, status) => {
      const text = prompt(run, phrase, step, extra)
      const sent = await refusal(
        member.client.conversation.submit(
          member.client.conversation.prepare(conversationId, text),
        ),
      )
      if (sent !== "allowed") {
        failures.push(`${JSON.stringify(text)} was refused ${sent}`)
        return null
      }
      return (await settled(asMember, conversationId, new Set(), text, status, failures))
        .turn
    }

    const before = provider.calls().length
    const answered = await ask(PHRASES.teamConnector, " team", "completed")
    if (!said(answered).includes(`${SAID.teamConnector}${TEAM_ACCOUNT}`))
      failures.push(
        `the team chat's connector call did not answer for ${TEAM_ACCOUNT}: ${said(answered).slice(0, 160)}`,
      )
    const made = provider.calls().slice(before)
    if (made.length !== 1 || made[0].account !== TEAM_ACCOUNT)
      failures.push(
        `the provider saw ${JSON.stringify(made)}, not one call as ${TEAM_ACCOUNT}`,
      )

    const personal = await ask(PHRASES.teamPersonal, " team", "failed")
    if (said(personal).includes(SAID.teamPersonal))
      failures.push("a team chat reached the stack's own MCP server")

    const own = prompt(run, PHRASES.teamPersonal, step, " own")
    const seen = await send(run, run.main.id, own, failures)
    const ownTurn = (await settled(run, run.main.id, seen, own, "completed", failures))
      .turn
    if (!said(ownTurn).includes(`${SAID.teamPersonal}30`))
      failures.push(
        `a personal chat did not reach the stack's own MCP server: ${said(ownTurn).slice(0, 160)}`,
      )
    const crossed = prompt(run, PHRASES.teamConnector, step, " own")
    const crossedFrom = provider.requests().length
    const crossedSeen = await send(run, run.main.id, crossed, failures)
    await settled(run, run.main.id, crossedSeen, crossed, "failed", failures)
    if (provider.requests().length !== crossedFrom)
      failures.push("a personal chat's turn reached the team connector's provider")

    const late = prompt(run, PHRASES.teamConnectorLate, step, " running")
    const lateSent = await refusal(
      member.client.conversation.submit(
        member.client.conversation.prepare(conversationId, late),
      ),
    )
    if (lateSent !== "allowed")
      failures.push(`${JSON.stringify(late)} was refused ${lateSent}`)
    const running = await waitFor(async () => {
      const view = await readWithReviews(member.client, conversationId)
      return view.messages.some(
        (each) => each.userText === late && each.status === "running",
      )
    }, 10_000)
    if (!running) failures.push("the late connector turn was never seen running")
    await admin.team.detachConnector(await profileRevision(), profileId, connectorId)
    attached = false
    const detachedFrom = provider.calls().length
    const refused = (
      await settled(asMember, conversationId, new Set(), late, "failed", failures)
    ).turn
    if (said(refused).includes(SAID.teamConnector))
      failures.push("a running team turn called a connector its profile no longer has")
    if (!JSON.stringify(refused ?? {}).includes("connector_use_denied"))
      failures.push(
        `the call after the detach was not refused by connector.use on its open session: ${JSON.stringify(refused?.error ?? said(refused)).slice(0, 200)}`,
      )
    if (provider.calls().length !== detachedFrom)
      failures.push("a call on a detached connector reached the provider")

    const next = await ask(PHRASES.teamConnector, " detached", "failed")
    if (said(next).includes(SAID.teamConnector))
      failures.push(
        "a team chat's next turn was offered a connector its profile no longer has",
      )
  } finally {
    if (connectorId) {
      if (attached)
        await admin.team
          .detachConnector(await profileRevision(), await group.profile(), connectorId)
          .catch(() => {})
      const { revision } = await admin.team.connectors()
      await admin.team
        .removeConnector(revision, connectorId)
        .catch((error) =>
          failures.push(`removing the connector: ${error?.message ?? error}`),
        )
    }
    await group.close()
  }
}
