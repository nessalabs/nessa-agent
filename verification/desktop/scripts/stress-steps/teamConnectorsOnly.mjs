import {
  PHRASES,
  SAID,
  LATE_PAUSE_MS,
  TEAM_CONNECTOR_NAME,
} from "../../../../scripts/mcp-test-server/scenarios/enterprise/P2-5b.mjs"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { CannotRun } from "../lib/cli.mjs"
import { groupWithPeople } from "../lib/stress-groups.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import {
  backToMain,
  INSTANCE,
  makeChannel,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"
import { consentInBrowser } from "../lib/team-consent.mjs"

export const plan = {
  knob: "teamConnectorsOnly",
  default: 1,
  needs: ["teamOAuth"],
  what: "a team chat, each turn typed into the window's composer by a member of the team, reaches its profile's connectors and nothing of its members': its turn calls the team connector and is answered for the account the admin signed in, never for the member; the stack's own MCP server, which every personal chat has, is not offered to it; a personal chat is not offered the team connector; and once the connector is detached from the profile while a turn runs, that turn's call on its open session is refused by connector.use before it reaches the provider, and the next turn reopens the agent without it",
  after: 312,
}

const TEAM_ACCOUNT = "team-admin@team.test"

/** The `connector.use` decisions the gateway recorded for `conversationId`. */
const decided = (run) => (conversationId) => {
  const dir = join(
    run.stack.gateway.directory,
    "ci",
    "instances",
    INSTANCE,
    "conversations",
    "audit",
    "connector-use",
  )
  return (existsSync(dir) ? readdirSync(dir) : [])
    .map((name) => JSON.parse(readFileSync(join(dir, name), "utf8")))
    .filter((each) => each.conversationId === conversationId)
}

const said = (turn) => (turn?.parts ?? []).map((part) => part.text ?? "").join("")

export default async function teamConnectorsOnlyStep(run, step, failures) {
  if (run.stack.agent === "opencode")
    throw new CannotRun("OpenCode refuses MCP tools and team profiles")
  const { page } = run
  const provider = run.stack.fixtures.teamOAuth
  const decisions = decided(run)
  const group = await groupWithPeople(run, step, "tc")
  const admin = group.admin
  let connectorId
  let attached = false
  let channelId
  const profileRevision = async () => (await admin.team.profiles()).revision
  try {
    const { membershipId, principalId } = await run.client.auth.session()
    await admin.groups.addMember(
      (await admin.groups.list()).revision,
      group.groupId,
      membershipId,
    )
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

    const channel = await makeChannel(run, failures, {
      name: `${group.name} connectors`,
      owner: group.name,
      coordinator: false,
    })
    if (!channel) return
    channelId = channel.channelId
    const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    const first = prompt(run, PHRASES.teamConnector, step, " team")
    const before = provider.calls().length
    await home.locator(css.field).fill(first)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(page, first),
      30_000,
    )
    if (!conversationId) {
      failures.push("the team chat's first message was never listed")
      return
    }
    const answered = (
      await settled(run, conversationId, new Set(), first, "completed", failures)
    ).turn
    if (!said(answered).includes(`${SAID.teamConnector}${TEAM_ACCOUNT}`))
      failures.push(
        `the team chat's connector call did not answer for ${TEAM_ACCOUNT}: ${said(answered).slice(0, 160)}`,
      )
    const made = provider.calls().slice(before)
    if (made.length !== 1 || made[0].account !== TEAM_ACCOUNT)
      failures.push(
        `the provider saw ${JSON.stringify(made)}, not one call as ${TEAM_ACCOUNT}`,
      )
    const ask = async (phrase, extra, status) => {
      const text = prompt(run, phrase, step, extra)
      const known = await send(run, conversationId, text, failures)
      return (await settled(run, conversationId, known, text, status, failures)).turn
    }

    const personal = await ask(PHRASES.teamPersonal, " team", "failed")
    if (said(personal).includes(SAID.teamPersonal))
      failures.push("a team chat reached the stack's own MCP server")

    const decided = decisions(conversationId)
    const allowed = decided.find((each) => each.decision?.allowed)
    if (
      !allowed ||
      allowed.connectorId !== connectorId ||
      allowed.method !== "tools/call" ||
      !allowed.executionId ||
      allowed.initiator?.principalId !== principalId ||
      !allowed.decision.policies.includes("connector.use")
    )
      failures.push(
        `the allowed connector call was not recorded for its turn and policy: ${JSON.stringify(decided).slice(0, 300)}`,
      )

    const late = prompt(run, PHRASES.teamConnectorLate, step, " running")
    const lateKnown = await send(run, conversationId, late, failures)
    const sentAt = Date.now()
    const running = await waitFor(async () => {
      const view = await readWithReviews(run.client, conversationId)
      return view.messages.some(
        (each) => each.userText === late && each.status === "running",
      )
    }, 10_000)
    if (!running) failures.push("the late connector turn was never seen running")
    await admin.team.detachConnector(await profileRevision(), profileId, connectorId)
    attached = false
    if (Date.now() - sentAt >= LATE_PAUSE_MS)
      failures.push(
        `the detach took ${Date.now() - sentAt} ms, past the late turn's ${LATE_PAUSE_MS} ms pause: the run was too slow to test a call after it`,
      )
    const detachedFrom = provider.calls().length
    const refused = (
      await settled(run, conversationId, lateKnown, late, "failed", failures)
    ).turn
    if (said(refused).includes(SAID.teamConnector))
      failures.push("a running team turn called a connector its profile no longer has")
    if (!JSON.stringify(refused ?? {}).includes("connector_use_denied"))
      failures.push(
        `the call after the detach was not refused by connector.use on its open session: ${JSON.stringify(refused?.error ?? said(refused)).slice(0, 200)}`,
      )
    if (provider.calls().length !== detachedFrom)
      failures.push("a call on a detached connector reached the provider")
    const refusedRecord = decisions(conversationId).find(
      (each) => each.decision?.allowed === false && each.executionId,
    )
    if (!refusedRecord || refusedRecord.initiator?.principalId !== principalId)
      failures.push(
        `the refused connector call was not recorded for its turn: ${JSON.stringify(decisions(conversationId)).slice(0, 300)}`,
      )

    const next = await ask(PHRASES.teamConnector, " detached", "failed")
    if (
      said(next).includes(SAID.teamConnector) ||
      JSON.stringify(next ?? {}).includes("connector_use_denied")
    )
      failures.push(
        `a team chat's next turn was offered a connector its profile no longer has: ${JSON.stringify(next?.error ?? said(next)).slice(0, 200)}`,
      )
  } finally {
    const cleanup = (what) => (error) =>
      failures.push(`${what}: ${error?.code ?? error?.message ?? error}`)
    if (connectorId) {
      if (attached)
        await profileRevision()
          .then(async (revision) =>
            admin.team.detachConnector(revision, await group.profile(), connectorId),
          )
          .catch(cleanup("detaching the connector"))
      await admin.team
        .connectors()
        .then(({ revision }) => admin.team.removeConnector(revision, connectorId))
        .catch(cleanup("removing the connector"))
    }
    await page.keyboard.press(keys.escape).catch(() => {})
    if (channelId) {
      const { owners } = await run.client.channels
        .ownerChoices()
        .catch(() => ({ owners: [] }))
      const person = owners.find((each) => each.owner.kind === "person")
      if (person)
        await run.client.channels
          .transfer({
            requestId: `${channelId}-back`,
            channelId,
            to: person.owner,
          })
          .catch(cleanup("moving the project back"))
    }
    await backToMain(run).catch(() => {})
    await group.close()
  }
}
