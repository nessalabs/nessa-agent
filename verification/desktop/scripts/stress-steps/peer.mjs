import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { spawn } from "node:child_process"
import { tmpdir } from "node:os"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  INSTANCE,
  answerCard,
  closeSettings,
  ended,
  expectShown,
  openLinkedDevices,
  peerExample,
  peerExampleBin,
  peerOutcome,
  prompt,
  settled,
  switchLinking,
  titleOf,
  untilTurn,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "peers",
  default: 1,
  what: "paired peer gateways granted comment and drive that leave a note and send a turn the window shows, then change the grant's tool rules twice mid-conversation: denying every tool refuses the next turn's review unasked, and denying none asks again; then the owner shares a folder with the peer, whose next turn reads it, is refused the file beside it, writes once the owner allows it, and the revoked grant stays listed",
  after: 20,
}

/**
 * peer: a paired peer gateway, granted comment and drive, leaves a
 * note and sends a turn; the window shows the note as a grant
 * and the turn, and the gateway's view and grant record name
 * that peer
 */
export default async function peerStep(run, step, failures) {
  // The owner sees the result in the window. The note and the turn are
  // sent by the paired gateway, on its own credential, after the owner
  // grants comment and drive. The composer's Send would be the owner.
  const note = `peer note ${step.index}`
  const drive = `${STRESS.reply} peer drive ${step.index}`
  const conversationId = randomUUID()
  const root = mkdtempSync(join(tmpdir(), "nessa-stress-peer-"))
  let linked = false
  try {
    linked = await run.exclusive(async () => {
      await openLinkedDevices(run.page)
      const on = await switchLinking(run, true, failures)
      if (on) await closeSettings(run.page)
      return on
    })
    if (!linked || failures.length) return
    await run.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
    })
    run.checked.push(conversationId)
    const stateRoot = join(root, "state")
    const cache = join(root, "cache")
    mkdirSync(stateRoot, { mode: 0o700 })
    mkdirSync(cache, { mode: 0o700 })
    const profile = join(root, "profile.json")
    writeFileSync(
      profile,
      JSON.stringify({
        stateRoot,
        stateDirectory: "device",
        cache,
        gatewayAddress: run.nativeAddress,
      }),
      { mode: 0o600 },
    )
    const { code, status } = await run.client.pairing.create({ enrollee: "gateway" })
    const enrollment = await enrollPeer(run, profile, code, status.invitationId)
    await run.client.conversation.share(conversationId, enrollment.credentialId, [
      "read",
      "comment",
    ])
    await run.client.conversation.share(
      conversationId,
      enrollment.credentialId,
      ["read", "comment", "drive"],
      { preset: "read_only_tools" },
    )
    const commented = peerExample(["comment", profile, conversationId, note])
    if (!commented.outcome?.successful)
      failures.push(
        `the peer's note was refused: ${commented.outcome?.refusal ?? commented.stderr ?? commented.error?.message ?? commented.status}`,
      )
    const driven = peerExample(["drive", profile, conversationId, drive])
    if (!driven.outcome?.successful)
      failures.push(
        `the peer's turn was refused: ${driven.outcome?.refusal ?? driven.stderr ?? driven.error?.message ?? driven.status}`,
      )
    if (failures.length) return
    await settled(run, conversationId, new Set(), drive, "completed", failures)
    const view = await run.client.conversation.read(conversationId)
    const saved = view.notes.find((each) => each.text === note)
    if (saved?.author.kind !== "grant")
      failures.push(
        `the gateway's view does not show the peer's note as a grant: ${JSON.stringify(saved?.author ?? null)}`,
      )
    await run.exclusive(async () => {
      await openStressConversation(
        run.page,
        conversationId,
        await titleOf(run, conversationId),
      )
      await expectShown(run.page, note, failures)
      await expectShown(run.page, drive, failures)
      if ((await run.page.locator('[data-note-author="grant"]').count()) < 1)
        failures.push("the window does not show the peer's note as a grant")
      if (run.evidence)
        await run.page
          .screenshot({
            path: join(run.evidence, `peer-${step.index}.png`),
            scale: "css",
          })
          .catch(() => {})
    })
    const uses = join(
      run.stack.gateway.directory,
      "ci",
      "instances",
      INSTANCE,
      "access-grants",
      "grant-uses",
    )
    const records = existsSync(uses)
      ? readdirSync(uses).map((name) =>
          JSON.parse(readFileSync(join(uses, name), "utf8")),
        )
      : []
    const mine = records.filter(
      (record) => record.target?.conversationId === conversationId,
    )
    for (const action of ["conversation.comment", "conversation.drive"]) {
      const recorded = mine.find((record) => record.target?.action === action)
      if (!recorded?.grant?.principalId?.startsWith("gateway:"))
        failures.push(
          `the grant record for ${action} does not name the peer: ${JSON.stringify(recorded ?? null)}`,
        )
    }
    await drivenUnderChangedRules(
      run,
      step,
      profile,
      conversationId,
      enrollment,
      failures,
    )
    // Folder grants walk the folder from a held handle, which Windows has not yet.
    if (process.platform !== "win32")
      await sharedFolder(run, step, profile, conversationId, enrollment, root, failures)
    log(
      `peer ${enrollment.credentialId} commented and drove ${conversationId} at epoch ${enrollment.accessEpoch}`,
    )
  } catch (error) {
    failures.push(`a granted peer could not comment and drive: ${error.message}`)
  } finally {
    if (linked) {
      await run.exclusive(async () => {
        await openStressConversation(run.page, run.main.id, run.main.title)
        await openLinkedDevices(run.page)
        if (await switchLinking(run, false, failures)) await closeSettings(run.page)
      })
    }
    rmSync(root, { recursive: true, force: true })
  }
}

async function drivenUnderChangedRules(
  run,
  step,
  profile,
  conversationId,
  enrollment,
  failures,
) {
  for (const [deny, asked] of [
    [["*"], false],
    [["no_such_tool"], true],
  ]) {
    const { policyRevision } = await run.client.conversation.share(
      conversationId,
      enrollment.credentialId,
      ["read", "comment", "drive"],
      { allow: [], deny },
    )
    const text = prompt(run, STRESS.permission, step, ` peer revision ${policyRevision}`)
    const driven = peerExample(["drive", profile, conversationId, text])
    if (!driven.outcome?.successful) {
      failures.push(
        `the peer's turn at revision ${policyRevision} was refused: ${driven.outcome?.refusal ?? driven.stderr ?? driven.status}`,
      )
      return
    }
    if (!asked) {
      let asking = false
      await waitFor(async () => {
        const current = await readWithReviews(run.client, conversationId)
        asking ||= current.permissions.length > 0
        const turn = current.messages.find((each) => each.userText === text)
        return asking || (turn && ended(turn))
      }, 60_000)
      if (asking)
        failures.push(
          `revision ${policyRevision}, which denies every tool, asked the owner`,
        )
    } else {
      await run.exclusive(async () => {
        await openStressConversation(
          run.page,
          conversationId,
          await titleOf(run, conversationId),
        )
        await answerCard(run, conversationId, "allow", failures, "Report the rows")
      })
    }
    const { turn, view } = await settled(
      run,
      conversationId,
      new Set(),
      text,
      "completed",
      failures,
    )
    const said = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
    const expected = asked ? SAYS.allowed : SAYS.denied
    if (!said.includes(expected))
      failures.push(
        `the peer's turn at revision ${policyRevision} did not say ${JSON.stringify(expected)}: ${JSON.stringify(said.slice(-120))}`,
      )
    if (view?.permissions?.length)
      failures.push(`a review is still open after revision ${policyRevision}'s turn`)
    await run.exclusive(async () => {
      await openStressConversation(
        run.page,
        conversationId,
        await titleOf(run, conversationId),
      )
      await expectShown(run.page, expected, failures)
    })
  }
}

export async function findDirectoryGrant(wire, matches) {
  let after
  for (;;) {
    const page = await wire.request("directory.grants", after ? { after } : {})
    const match = page.grants.find(matches)
    if (match || page.next === undefined) return match
    if (
      typeof page.next !== "string" ||
      !page.next ||
      (after && Buffer.compare(Buffer.from(after), Buffer.from(page.next)) >= 0)
    )
      throw new Error("directory.grants returned an invalid continuation")
    after = page.next
  }
}

/**
 * The owner shares one folder with the paired peer. On Claude the peer's
 * next turn reads a file there, is refused the file beside the folder, and
 * writes once the owner allows it; then the grant is revoked and stays
 * listed. Codex runs commands without asking, so its turn is refused.
 */
async function sharedFolder(
  run,
  step,
  profile,
  conversationId,
  enrollment,
  root,
  failures,
) {
  const folder = join(root, "shared")
  mkdirSync(folder)
  const notes = `folder notes ${step.index}`
  writeFileSync(join(folder, "notes.txt"), notes)
  writeFileSync(join(root, "outside.txt"), "outside")
  const shared = await run.client.wire.request("directory.share", {
    requestId: `folder-${step.index}`,
    credentialId: enrollment.credentialId,
    path: folder,
    capabilities: ["read", "write"],
  })
  if (!(shared.revision > 0)) {
    failures.push(`directory.share answered ${JSON.stringify(shared)}`)
    return
  }
  const text = `${STRESS.folder} ${step.index}`
  const driven = peerExample(["drive", profile, conversationId, text])
  if (run.stack.agent !== "claude") {
    const refusal = JSON.stringify(driven.outcome?.refusal ?? driven.stderr)
    if (driven.outcome?.successful || !refusal.includes("drive_policy_unenforceable"))
      failures.push(
        `a ${run.stack.agent} turn under a folder grant was not refused: ${refusal}`,
      )
    await run.client.wire.request("directory.revoke", {
      requestId: `folder-revoke-${step.index}`,
      credentialId: enrollment.credentialId,
    })
    return
  }
  if (!driven.outcome?.successful) {
    failures.push(
      `the peer's folder turn was refused: ${driven.outcome?.refusal ?? driven.stderr ?? driven.status}`,
    )
    return
  }
  const { permissionTargets } = await import("@nessa/client")
  const answered = new Set()
  const { turn } = await untilTurn(run, conversationId, { text }, (current, view) => {
    const waiting = view.permissions[0]
    if (waiting && !answered.has(waiting.review)) {
      answered.add(waiting.review)
      const allow = waiting.options.find((each) => each.effect === "allow")
      void run.client.conversation
        .answer(permissionTargets(view)[0], allow.id)
        .catch(() => answered.delete(waiting.review))
    }
    return current.status === "completed"
  })
  const said = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
  const expected = `${SAYS.folder}${notes} | the folder grant does not allow this`
  if (!said.includes(expected) || !said.endsWith("| true | notes.txt"))
    failures.push(
      `the folder turn said ${said.slice(0, 300)}, not ${expected} ... | true | notes.txt`,
    )
  const written = join(folder, "reply.txt")
  if (!existsSync(written) || readFileSync(written, "utf8") !== `written ${text}`)
    failures.push("the owner-approved write did not reach the shared folder")
  const path = realpathSync(folder)
  const live = await findDirectoryGrant(run.client.wire, (each) => each.path === path)
  await run.client.wire.request("directory.revoke", {
    requestId: `folder-revoke-${step.index}`,
    credentialId: enrollment.credentialId,
  })
  const kept =
    live &&
    (await findDirectoryGrant(
      run.client.wire,
      (each) => each.receiverId === live.receiverId,
    ))
  if (!live || !kept || kept.path !== undefined || kept.capabilities.length !== 0)
    failures.push(
      `a revoked folder grant is not listed as revoked: ${JSON.stringify(kept)}`,
    )
  else log(`folder ${folder} read, refused outside, written and revoked`)
}

/**
 * Enroll a peer gateway against `invitationId` with `code`, approving the
 * claimed key while `pair` holds the invitation. The credential id is the
 * one `status` names once the enrollment is active.
 */
async function enrollPeer(run, profile, code, invitationId) {
  const child = spawn(peerExampleBin(), ["pair", profile, "peer"], {
    stdio: ["pipe", "pipe", "pipe"],
  })
  let stdout = ""
  let stderr = ""
  child.stdout.setEncoding("utf8")
  child.stderr.setEncoding("utf8")
  child.stdout.on("data", (chunk) => {
    stdout += chunk
  })
  child.stderr.on("data", (chunk) => {
    stderr += chunk
  })
  child.stdin.end(`${code}\n`)
  const exited = new Promise((resolve) => {
    child.once("exit", (status) => resolve(status))
  })
  const streamsClosed = Promise.all([
    new Promise((resolve) => child.stdout.on("close", resolve)),
    new Promise((resolve) => child.stderr.on("close", resolve)),
  ])
  try {
    const deviceKey = await waitFor(async () => {
      try {
        return (await run.client.pairing.status(invitationId)).claimedDeviceKey ?? false
      } catch {
        return false
      }
    }, 30_000)
    if (!deviceKey)
      throw new Error(
        `the peer never claimed its invitation: ${stderr.trim() || stdout.trim()}`,
      )
    const approved = await run.client.pairing.approve(invitationId, deviceKey)
    if (approved.activationStopped)
      throw new Error(
        `the peer's approval stopped ${approved.activationStopped}: ${approved.status.phase}`,
      )
    const status = await Promise.race([exited, sleep(30_000).then(() => "timeout")])
    if (status === "timeout")
      throw new Error(`the peer's enrollment did not finish: ${stderr.trim()}`)
    await streamsClosed
    let enrollment = peerOutcome(stdout)?.enrollment
    for (let tries = 0; enrollment?.phase !== "active" && tries < 40; tries += 1) {
      await sleep(250)
      const read = peerExample(["status", profile])
      enrollment = read.outcome?.enrollment ?? enrollment
      if (tries === 39 && enrollment?.phase !== "active")
        throw new Error(
          `the peer did not become active (${enrollment?.phase ?? "no status"}): ${read.stderr || stderr.trim()}`,
        )
    }
    if (!enrollment?.credentialId)
      throw new Error(
        `the peer enrollment named no credential: ${JSON.stringify(enrollment)}`,
      )
    return enrollment
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL")
    await exited
  }
}
