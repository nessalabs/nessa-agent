import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  writeFileSync,
} from "node:fs"
import { spawnSync } from "node:child_process"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { connectClient, scriptedLaunch } from "../lib/gateway-stack.mjs"
import { metadataFile, schemaVersion } from "../lib/stress-upgrade.mjs"
import { explain } from "../lib/stress-shared.mjs"
import { log } from "../lib/cli.mjs"
import { freePort } from "../lib/server.mjs"
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "storeResets",
  default: 1,
  what: "checks that every chat the run made is kept under its person owner, then starts a gateway of its own onto conversation stores from an older build (started again, empty) and from a newer one (refused, left as it was)",
  after: 310,
}

/**
 * storeReset: chats are keyed by their owner, a person or a group
 * (docs/state/services/storage/conversation-store-reset.md). Every
 * conversation the run's gateway holds names a person owner and the
 * organization it was made in, and so does every channel. A gateway of
 * this step's own, stopped, has its metadata turned into an older build's
 * file, with a session record beside it: started again, it lists nothing,
 * its file is at this build's version and the session record is gone. Its
 * metadata turned into a newer build's file, it refuses to start and the
 * file keeps its version and rows.
 */
export default async function storeResetStep(run, step, failures) {
  failures.push(...ownersArePeople(run))
  const launch = scriptedLaunch(run.stack.agent, { scenario: run.stack.scenario })
  let gateway
  try {
    gateway = await startLocalGateway({
      stage: "ci",
      agent: run.stack.agent,
      port: await freePort(),
      instance: INSTANCE,
      agentArgv: launch.command.argv,
      stagedRuntime: launch.command.stagedRuntime,
      semanticArgs: launch.command.semanticArgs,
      model: launch.command.model,
      mcpServers: [],
    })
  } catch (error) {
    failures.push(`the store reset gateway did not start: ${explain(error)}`)
    return
  }
  try {
    const path = metadataFile(gateway.directory)
    const sessions = join(path, "..", "sessions")
    await gateway.restart("SIGTERM", () => {
      const database = new DatabaseSync(path)
      database.exec(`INSERT INTO catalogue_owners VALUES ('org', 'person', 'older', 1);
        INSERT INTO conversations (id, organization_id, owner_kind, owner_id,
          creator_surface, creation_action, creation_requested_at_ms, agent, model,
          approval_mode, creation_revision, change_revision, creator_id,
          creation_owner_kind, creation_owner_id)
        VALUES ('older-chat', 'org', 'person', 'older', 'panel', 'create', 1,
          'claude', 'm', 'ask', 1, 1, 'older', 'person', 'older');
        PRAGMA user_version = ${CURRENT - 1};`)
      database.close()
      mkdirSync(sessions, { recursive: true, mode: 0o700 })
      writeFileSync(join(sessions, "older-session"), "older\n", { mode: 0o600 })
    })
    log(`storeReset: restarted on a version ${CURRENT - 1} metadata file`)
    if (schemaVersion(path) !== CURRENT)
      failures.push(
        `an older metadata file was left at ${schemaVersion(path)}, not ${CURRENT}`,
      )
    if (rows(path) !== 0) failures.push("an older build's conversations were kept")
    if (existsSync(join(sessions, "older-session")))
      failures.push("an older build's session record outlived its metadata")
    // Every store under the folder (installed apps, issues, grants as well as
    // chats) must be open in the new folder, not the one the reset removed.
    const stale = removedFilesHeld(gateway.server.pid)
    if (stale.length)
      failures.push(`the gateway still writes to the removed folder: ${stale.join(", ")}`)
    const client = await connectClient(gateway, INSTANCE)
    try {
      const { conversations } = await client.conversation.list({})
      if (conversations.length)
        failures.push(`the started-again gateway lists ${conversations.length} chats`)
    } finally {
      client.close()
    }
    let refused = false
    await gateway
      .restart("SIGTERM", () => {
        const database = new DatabaseSync(path)
        database.exec(`INSERT INTO catalogue_owners VALUES ('org', 'person', 'newer', 1);
          INSERT INTO conversations (id, organization_id, owner_kind, owner_id,
            creator_surface, creation_action, creation_requested_at_ms, agent, model,
            approval_mode, creation_revision, change_revision, creator_id,
          creation_owner_kind, creation_owner_id)
          VALUES ('newer-chat', 'org', 'person', 'newer', 'panel', 'create', 1,
            'claude', 'm', 'ask', 1, 1, 'newer', 'person', 'newer');
          PRAGMA user_version = ${CURRENT + 1};`)
        database.close()
      })
      .catch(() => {
        refused = true
      })
    if (!refused) failures.push("a gateway started on a newer build's metadata file")
    if (schemaVersion(path) !== CURRENT + 1 || rows(path) !== 1)
      failures.push("a newer build's metadata file was changed")
  } catch (error) {
    failures.push(`the store reset check failed: ${explain(error)}`)
  } finally {
    await gateway.stop().catch(() => {})
  }
}

const INSTANCE = "store-reset"

const OWNER_KINDS = new Set(["person", "group"])

/** The metadata version this build writes (`schema.sql`'s last line). */
const CURRENT = Number(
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

/** Files under a conversations folder the process holds open after they were removed (Linux only). */
function removedFilesHeld(pid) {
  const fds = `/proc/${pid}/fd`
  if (!existsSync(fds)) return []
  return openTargets(fds).filter(
    (target) => target.includes("/conversations") && target.endsWith(" (deleted)"),
  )
}

/** The fd targets, read through sudo when the non-dumpable gateway closes them to this user. */
function openTargets(fds) {
  try {
    return readdirSync(fds).map((fd) => {
      try {
        return readlinkSync(join(fds, fd))
      } catch {
        return ""
      }
    })
  } catch (error) {
    if (error?.code !== "EACCES") throw error
    const listed = spawnSync(
      "sudo",
      ["-n", "find", fds, "-mindepth", "1", "-printf", "%l\n"],
      {
        encoding: "utf8",
      },
    )
    if (listed.status !== 0)
      throw new Error(
        `${fds} is closed to this user and sudo could not read it: ${listed.stderr.trim()}`,
        { cause: error },
      )
    return listed.stdout.split("\n").filter(Boolean)
  }
}

function rows(path) {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return database.prepare("SELECT count(*) AS n FROM conversations").get().n
  } finally {
    database.close()
  }
}

/**
 * What is wrong with the owners the run's own gateway keeps: every
 * conversation and every channel names a person or a group, in an
 * organization.
 */
function ownersArePeople(run) {
  const failures = []
  const path = metadataFile(run.stack.gateway.directory)
  const read = (file, sql) => {
    const database = new DatabaseSync(file, { readOnly: true })
    try {
      return database.prepare(sql).all()
    } finally {
      database.close()
    }
  }
  const owners = read(
    path,
    "SELECT DISTINCT organization_id, owner_kind, owner_id FROM conversations",
  )
  if (owners.length === 0) failures.push("the run's gateway holds no conversation")
  for (const owner of owners)
    if (!OWNER_KINDS.has(owner.owner_kind) || !owner.organization_id || !owner.owner_id)
      failures.push(`a conversation is owned by ${JSON.stringify(owner)}`)
  const channels = join(path, "..", "channels.sqlite3")
  if (existsSync(channels))
    for (const owner of read(
      channels,
      "SELECT DISTINCT organization_id, owner_kind, owner_id FROM channels",
    ))
      if (!OWNER_KINDS.has(owner.owner_kind) || !owner.organization_id || !owner.owner_id)
        failures.push(`a channel is owned by ${JSON.stringify(owner)}`)
  return failures
}
