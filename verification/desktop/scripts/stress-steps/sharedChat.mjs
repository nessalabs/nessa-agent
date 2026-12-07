import { join } from "node:path"
import { composerControls, css, keys, selectorFor } from "../lib/selectors.mjs"
import { connectClient, scriptedLaunch, waitFor } from "../lib/gateway-stack.mjs"
import { freePort } from "../lib/server.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { dock, sessionRow, setWindowLinking } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "sharedChats",
  default: 1,
  what: "a granted chat opened from the follower's window: the open transcript receives a follow-up, a composed message is refused, and unshare takes the chat off the list",
  after: 230,
  make: (knobs) =>
    Array.from({ length: knobs.sharedChats }, (_, slot) => ({
      kind: "sharedChat",
      slot,
    })),
}

/**
 * A chat the grantor shared, opened in this window from the follower's
 * cache. The transcript is the cache's. A message typed here is refused
 * and is not on the grantor. Unshare takes the row off the list.
 */
export default async function sharedChatStep(run, step, failures) {
  const grantor = await startGrantor(run)
  const enrolled = {}
  let linked = false
  try {
    linked = true
    await setWindowLinking(run, true)
    const opened = await grantSharedChat(run, grantor, step, enrolled)
    // The chat is in the default channel. A step before this one can leave
    // the list on another channel, or fold the list, and the row is then
    // not visible there.
    await run.page
      .locator(`${css.sidebar} nav`)
      .getByText("Conversations", { exact: true })
      .first()
      .click({ timeout: 10_000 })
      .catch(() => {})
    if ((await run.page.locator(css.workspace).getAttribute("data-list")) !== "open")
      await run.page.keyboard.press(keys.toggleSessionList)
    const columns = await run.page.locator(css.sessionList).count()
    const listedRow = run.page.locator(
      columns
        ? selectorFor.sessionListRowFor(opened.id)
        : selectorFor.stressTreeSessionFor(opened.id),
      { hasText: opened.title },
    )
    const shown = await listedRow.waitFor({ state: "visible", timeout: 60_000 }).then(
      () => true,
      () => false,
    )
    if (!shown)
      throw new Error(`the granted chat never appeared in the window (${opened.id})`)
    await openStressConversation(run.page, opened.id, opened.title)
    const transcript = await waitFor(
      async () => (await run.page.locator(".workspace-transcript").count()) === 1,
      10_000,
    )
    if (!transcript) failures.push("the granted chat opened no transcript")
    const copied = await waitFor(async () => {
      const text = await run.page.locator(".workspace-transcript").innerText()
      return text.includes("hello from the grantor") ? text : null
    }, 15_000)
    if (!copied) failures.push("the granted chat did not show what the grantor said")
    const followerView = await run.client.conversation.read(opened.id)
    const said = (view) =>
      (view.messages ?? []).map((message) => message.userText).filter((text) => text)
    const followerSaid = said(followerView)
    const grantorSaid = said(await grantor.client.conversation.read(opened.id))
    const prefix = JSON.stringify(grantorSaid.slice(0, followerSaid.length))
    if (
      !followerSaid.includes("hello from the grantor") ||
      JSON.stringify(followerSaid) !== prefix
    )
      failures.push(
        `the copied transcript ${JSON.stringify(followerSaid)} is not the grantor's ${JSON.stringify(grantorSaid)}`,
      )
    const synced = await waitFor(async () => {
      const peer = (await run.client.peer.list()).items.find((item) =>
        Buffer.from(item.peerKey).equals(Buffer.from(enrolled.peerKey)),
      )
      return peer?.sync?.state === "synced" && peer.sync.conversations === 1
    }, 15_000)
    if (!synced)
      throw new Error("the follower did not finish the initial shared chat copy")
    const pilot = run.desktopLiveRecord
      ? await armedLivePage(run.stack.gateway.log, grantor.log, opened.id)
      : undefined
    const marker = `Grantor follow-up ${randomUUID()}`
    await grantor.client.conversation.submit(
      grantor.client.conversation.prepare(opened.id, marker),
    )
    const saved = await waitFor(async () => {
      const view = await run.client.conversation.read(opened.id)
      return said(view).filter((text) => text === marker).length === 1
    }, 15_000)
    if (!saved)
      throw new Error("the retained cache did not apply the grantor's follow-up")
    const paneMarker = run.page
      .locator(".workspace-transcript")
      .getByText(marker, { exact: true })
    const painted = await waitFor(
      async () => (await paneMarker.count()) === 1 && (await paneMarker.isVisible()),
      10_000,
    )
    if (!painted)
      throw new Error("the saved follow-up never appeared once in the open pane")
    if (pilot) await pilot.paint()
    if (run.evidence)
      await run.page.screenshot({
        path: join(run.evidence, `shared-chat-follow-up-${run.engine}-${step.index}.png`),
      })
    const note = `a note composed on the follower ${step.index}`
    const box = dock(run.page).locator("textarea")
    await box.fill(note)
    await dock(run.page)
      .getByRole(...composerControls.send)
      .click()
    const refused = await waitFor(async () => {
      const banner = run.page.locator("[data-send-failure], [data-unsent]")
      if ((await banner.count()) < 1) return null
      return banner.first().innerText()
    }, 15_000)
    // The transcript says it under the message (`Couldn't send`). The
    // overview card carries the gateway code. Either is the refusal.
    if (
      !refused ||
      (!refused.includes("capabilities_refused") && !/couldn.t send/i.test(refused))
    )
      failures.push(
        `the follower's send was ${JSON.stringify(refused)}, not capabilities_refused`,
      )
    const grantorView = await grantor.client.conversation.read(opened.id)
    if (JSON.stringify(grantorView).includes(note))
      failures.push("the follower's note was written on the grantor")
    if (pilot) {
      await openStressConversation(run.page, run.main.id, run.main.title)
      const hidden = `Grantor follow-up after leaving the pane ${randomUUID()}`
      await grantor.client.conversation.submit(
        grantor.client.conversation.prepare(opened.id, hidden),
      )
      const resumed = await waitFor(async () => {
        const view = await run.client.conversation.read(opened.id)
        return said(view).includes(hidden) && pilot.productResumed()
      }, 25_000)
      if (!resumed)
        throw new Error("Product did not resume after focus left the warm pane")
      process.stderr.write("shared chat focus switch restored Product copying\n")
    }
    await grantor.client.conversation.unshare(opened.id, opened.credentialId)
    const gone = await waitFor(
      async () => (await sessionRow(run.page, opened.id).count()) === 0,
      60_000,
    )
    if (!gone) failures.push("unshare left the granted chat in the window")
    await openStressConversation(run.page, run.main.id, run.main.title)
  } finally {
    if (enrolled.peerKey)
      await run.client.peer.forget({ peerKey: enrolled.peerKey }).catch((error) => {
        failures.push(`the grantor was not forgotten: ${error.message ?? error}`)
      })
    if (linked)
      await setWindowLinking(run, false).catch((error) => {
        failures.push(`linking was not turned back off: ${error.message ?? error}`)
      })
    await grantor.close()
  }
}

async function armedLivePage(followerLog, originLog, id) {
  const lines = (log, message) =>
    log()
      .split("\n")
      .filter((line) => line.includes(id) && line.includes(message))
  const productRequests = () => lines(originLog, "Product record request").length
  const liveCommits = () => lines(followerLog, "retained LivePage committed").length
  const armed = await waitFor(
    async () =>
      lines(followerLog, "retained LivePage accepted").some((line) =>
        line.includes('route="direct"'),
      ) && lines(followerLog, "retained LivePage arming").length > 0,
    25_000,
  )
  if (!armed) throw new Error("the focused retained chat never armed direct LivePage")
  const productBefore = productRequests()
  const liveBefore = liveCommits()
  return {
    async paint() {
      const advanced = await waitFor(async () => liveCommits() > liveBefore, 2_000)
      const requests = productRequests() - productBefore
      if (!advanced || requests !== 0)
        throw new Error(
          `focus delivery had ${liveCommits() - liveBefore} LivePage commits and ${requests} Product requests`,
        )
      process.stderr.write(
        `shared chat visible paint: ${liveCommits() - liveBefore} LivePage commits, ${requests} Product requests\n`,
      )
    },
    productResumed: () => productRequests() > productBefore,
  }
}

/** A second gateway that owns the chat this window will open. Native is on. */
async function startGrantor(run) {
  const port = await freePort()
  const listen = await freePort()
  const address = `127.0.0.1:${listen}`
  const launch = scriptedLaunch(run.stack.agent, { scenario: run.stack.scenario })
  let gateway
  try {
    gateway = await startLocalGateway({
      stage: "ci",
      agent: run.stack.agent,
      port,
      instance: "shared-chat-grantor",
      agentArgv: launch.command.argv,
      stagedRuntime: launch.command.stagedRuntime,
      semanticArgs: launch.command.semanticArgs,
      model: launch.command.model,
      mcpServers: [],
      signedOut: true,
      native: {
        enabled: true,
        listenAddress: address,
        ...(run.desktopLiveRecord ? { recordCarrier: true } : {}),
      },
      environment: run.desktopLiveRecord
        ? { RUST_LOG: "info,nessa_gateway::product::record_read::dispatch=debug" }
        : undefined,
    })
    const client = await connectClient(gateway, "shared-chat-grantor", "panel")
    return {
      client,
      address,
      log: gateway.log,
      close: async () => {
        client.close()
        await gateway.stop()
      },
    }
  } catch (error) {
    await gateway?.stop()
    throw error
  }
}

/**
 * Share one renamed chat from `grantor` to this window's gateway, and wait
 * until the window's list names it.
 */
function samePeerKey(left, right) {
  return (
    left?.length === right?.length && left.every((byte, index) => byte === right[index])
  )
}

async function grantSharedChat(run, grantor, step, enrolled) {
  const id = randomUUID()
  const title = `Shared chat ${step.index}`
  await grantor.client.conversation.create({
    conversationId: id,
    agent: run.stack.agent,
  })
  // A conversation nothing was said in has no summary, so a rename is not
  // stored and the follower's row has no title. Say something, then name it,
  // and wait until the grantor's list shows that title before the follower
  // copies the catalogue.
  await grantor.client.conversation.submit(
    grantor.client.conversation.prepare(id, "hello from the grantor"),
  )
  const said = await waitFor(async () => {
    const row = (await grantor.client.conversation.list({})).conversations.find(
      (each) => each.conversationId === id && each.title,
    )
    return row ?? null
  }, 30_000)
  if (!said) throw new Error("the granted chat was never listed on the grantor")
  await grantor.client.conversation.rename(id, title)
  const named = await waitFor(async () => {
    const row = (await grantor.client.conversation.list({})).conversations.find(
      (each) => each.conversationId === id && each.title === title,
    )
    return row ?? null
  }, 15_000)
  if (!named) throw new Error("the grantor did not keep the shared chat's title")
  const created = await grantor.client.pairing.create({ enrollee: "gateway" })
  const joined = await run.client.peer.enroll({
    address: grantor.address,
    code: created.code,
  })
  enrolled.peerKey = joined.peerKey
  let claimed
  for (let tries = 0; tries < 40 && !claimed; tries += 1) {
    claimed = (await grantor.client.pairing.status(created.status.invitationId))
      .claimedDeviceKey
    if (!claimed) await sleep(250)
  }
  if (!claimed) throw new Error("the follower never claimed the grantor's invitation")
  const approved = await grantor.client.pairing.approve(
    created.status.invitationId,
    claimed,
  )
  if (approved.activationStopped)
    throw new Error(`approving the follower stopped: ${approved.activationStopped}`)
  const peer = await waitFor(async () => {
    const found = (await run.client.peer.list()).items.find((item) =>
      samePeerKey(item.peerKey, enrolled.peerKey),
    )
    return found?.phase === "active" && found.credentialId ? found : null
  }, 45_000)
  if (!peer?.credentialId) {
    const found = (await run.client.peer.list()).items.find((item) =>
      samePeerKey(item.peerKey, enrolled.peerKey),
    )
    throw new Error(
      `the follower has no credential for the grantor (${found?.phase ?? "absent"})`,
    )
  }
  await grantor.client.conversation.share(id, peer.credentialId, ["read"])
  await run.client.peer.follow({
    peerKey: peer.peerKey,
    conversations: [id],
    keepBytes: 268435456,
  })
  const listed = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    return conversations.some((each) => each.conversationId === id) ? id : null
  }, 45_000)
  if (!listed) throw new Error("the granted chat never joined the follower's list")
  return { id, title, credentialId: peer.credentialId }
}
