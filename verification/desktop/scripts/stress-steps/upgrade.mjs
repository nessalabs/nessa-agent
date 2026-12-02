import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  asOlderBuild,
  asOlderHere,
  metadataFile,
  schemaVersion,
} from "../lib/stress-upgrade.mjs"
import { connectClient } from "../lib/gateway-stack.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { randomUUID } from "node:crypto"
import { INSTANCE, explain, prompt, settled } from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "upgrades",
  default: 1,
  what: "gateway restarts onto conversation metadata turned back into an older build's file, which it upgrades and keeps, and onto every place record turned back into an older build's placement and binding files",
  shuffled: 490,
}

/**
 * upgrade: the gateway is stopped, its conversation metadata turned
 * back into the file an older build wrote (version 6, or 7
 * when a newer table holds rows) and every place record into
 * an older build's placement and binding files, and started
 * again: it upgrades the file to the current version, lists every
 * conversation it listed before, and the message sent in the
 * window after it is answered
 */
export default async function upgradeStep(run, step, failures) {
  const listed = async () =>
    (await run.client.conversation.list({})).conversations
      .map((each) => each.conversationId)
      .sort()
  // A conversation an older build placed on another computer: talked to
  // here first, so it has history to keep readable.
  const stranded = randomUUID()
  const strandedText = prompt(run, STRESS.reply, step, " stranded")
  try {
    await run.client.conversation.create({
      conversationId: stranded,
      agent: run.stack.agent,
    })
    await run.client.conversation.submit(
      run.client.conversation.prepare(stranded, strandedText),
    )
  } catch (error) {
    failures.push(`the conversation to strand was refused: ${explain(error)}`)
    return
  }
  await settled(run, stranded, new Set(), strandedText, "completed", failures)
  if (failures.length) return
  await run.exclusive(async () => {
    const before = await listed()
    const path = metadataFile(run.stack.gateway.directory)
    let older
    await run.restartConsole.during(run.opened, async () => {
      const count = failures.length
      const old = run.client
      run.restarts += 1
      await run.stack.gateway.restart("SIGTERM", async () => {
        older = asOlderBuild(path)
        // And the main conversation's place as an older build kept it:
        // this build writes no place record, and reads that one as here.
        asOlderHere(conversationsOf(run), run.main.id)
        // And one of them as an older build placed it: on a paired
        // worker, which no build runs now (ADR 1417).
        strandOnWorker(conversationsOf(run), stranded)
      })
      old.close()
      run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
      log(`upgrade: restarted on a version ${older} file and an older place record`)
      if (older === CURRENT_METADATA_VERSION)
        failures.push(
          "the conversation metadata could not be downgraded without losing its app namespace",
        )
      const version = schemaVersion(path)
      if (version !== CURRENT_METADATA_VERSION)
        failures.push(
          `the gateway left the version ${older} file at ${version}, not ${CURRENT_METADATA_VERSION}`,
        )
      const after = await listed()
      if (JSON.stringify(after) !== JSON.stringify(before))
        failures.push(
          `the upgraded gateway lists ${after.length} conversations, not the ${before.length} it did`,
        )
      failures.push(...(await strandedStaysReadable(run, step, stranded, strandedText)))
      // The upgraded gateway still answers the conversation, in the
      // window: that answer comes over the window's new connection, so
      // the refused connections while it was down are the restart's.
      if (failures.length === count) {
        // Spend the original Send-click budget on browser recovery and the
        // click together. The Node client above is a different connection.
        const sendBy = Date.now() + 10_000
        if (!(await run.restartConsole.readable(sendBy - Date.now())))
          failures.push("the browser workspace did not recover before the upgraded Send")
        else await replyStep(run, step, failures, sendBy)
      }
      return failures.length === count
    })
  })
}

/** The conversation metadata version this build writes (`schema.sql`'s last line). */
const CURRENT_METADATA_VERSION = Number(
  /PRAGMA user_version = (\d+);\s*$/.exec(
    readFileSync(
      new URL(
        "../../../../crates/nessa-conversation/src/infrastructure/schema.sql",
        import.meta.url,
      ),
      "utf8",
    ),
  )[1],
)

/**
 * Writes conversation `id`'s place as an older build kept one placed on a
 * paired worker: a `placements/<id>.json` naming that worker, and no record
 * of this build's own.
 */
function strandOnWorker(conversations, id) {
  rmSync(join(conversations, "places", `${id}.json`), { force: true })
  mkdirSync(join(conversations, "placements"), { recursive: true, mode: 0o700 })
  writeFileSync(
    join(conversations, "placements", `${id}.json`),
    `${JSON.stringify({ schemaVersion: 1, host: `peer:${"ab".repeat(32)}` })}\n`,
    { mode: 0o600 },
  )
}

/**
 * What is wrong with a conversation an older build placed on another
 * computer, read by this one: it must stay listed and readable, its message
 * still there, and a new message must be refused environment_not_configured
 * with nothing run (ADR 1417).
 */
async function strandedStaysReadable(run, step, id, text) {
  const failures = []
  const { conversations } = await run.client.conversation.list({})
  if (!conversations.some((each) => each.conversationId === id))
    failures.push("the conversation placed on a worker is no longer listed")
  const transcript = (messages) =>
    messages.map(({ executionId, userText }) => [executionId, userText])
  let before
  try {
    const view = await run.client.conversation.read(id)
    before = transcript(view.messages)
    if (!view.messages.some((each) => each.userText === text))
      failures.push("the conversation placed on a worker lost its history")
  } catch (error) {
    failures.push(`the conversation placed on a worker cannot be read: ${explain(error)}`)
  }
  const again = prompt(run, STRESS.reply, step, " stranded again")
  const refused = await run.client.conversation
    .submit(run.client.conversation.prepare(id, again))
    .then(
      () => null,
      (error) => error,
    )
  if (refused?.code !== "environment_not_configured")
    failures.push(
      `a message to the conversation placed on a worker was ${refused ? `refused ${explain(refused)}` : "taken"}, not refused environment_not_configured`,
    )
  try {
    const after = transcript((await run.client.conversation.read(id)).messages)
    if (before && JSON.stringify(after) !== JSON.stringify(before))
      failures.push("the refused send changed the conversation placed on a worker")
  } catch (error) {
    failures.push(
      `the conversation placed on a worker cannot be re-read: ${explain(error)}`,
    )
  }
  return failures
}

/** The gateway's conversations directory, where it keeps place records. */
const conversationsOf = (run) =>
  join(run.stack.gateway.directory, "ci", "instances", INSTANCE, "conversations")
