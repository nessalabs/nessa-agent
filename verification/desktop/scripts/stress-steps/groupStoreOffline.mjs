import { existsSync, mkdirSync, renameSync, rmdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { connectClient, scriptedLaunch } from "../lib/gateway-stack.mjs"
import { metadataFile } from "../lib/stress-upgrade.mjs"
import { refusal } from "../lib/stress-groups.mjs"
import { explain } from "../lib/stress-shared.mjs"
import { freePort } from "../lib/server.mjs"
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "groupStoresOffline",
  default: 1,
  what: "a group that owns nothing is not deleted while a work store did not open (group_store_unavailable), and is once it opens again",
  after: 310,
}

/**
 * groupStoreOffline: a gateway of this step's own makes a group that owns
 * nothing. Started again with its issue store unable to open, the group is
 * not deleted: a store that did not open may still hold the group's work
 * on disk, so it cannot tell. Started again with the store back, the group
 * is deleted.
 */
export default async function groupStoreOfflineStep(run, step, failures) {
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
    failures.push(`the store offline gateway did not start: ${explain(error)}`)
    return
  }
  try {
    const groupId = await asAdmin(gateway, async (admin) => {
      const listed = await admin.groups.list()
      const made = await admin.groups.create(
        listed.revision,
        listed.groups[0].id,
        `offline s${run.knobs.seed} ${step.index}`,
      )
      return made.groupId
    })
    const store = join(dirname(metadataFile(gateway.directory)), "issues.sqlite3")
    const files = [store, `${store}-wal`, `${store}-shm`]
    await gateway.restart("SIGTERM", () => {
      for (const file of files) if (existsSync(file)) renameSync(file, `${file}.aside`)
      mkdirSync(store)
    })
    const offline = await asAdmin(gateway, deleteGroup(groupId))
    if (offline !== "group_store_unavailable")
      failures.push(
        `deleting a group while the issue store did not open: ${offline}, not group_store_unavailable`,
      )
    await gateway.restart("SIGTERM", () => {
      rmdirSync(store)
      for (const file of files)
        if (existsSync(`${file}.aside`)) renameSync(`${file}.aside`, file)
    })
    const online = await asAdmin(gateway, deleteGroup(groupId))
    if (online !== "allowed")
      failures.push(
        `deleting a group that owns nothing once every store opened: ${online}`,
      )
  } catch (error) {
    failures.push(`the store offline check failed: ${explain(error)}`)
  } finally {
    await gateway.stop().catch(() => {})
  }
}

const INSTANCE = "group-store-offline"

async function asAdmin(gateway, use) {
  const admin = await connectClient(gateway, INSTANCE)
  try {
    return await use(admin)
  } finally {
    admin.close()
  }
}

const deleteGroup = (groupId) => async (admin) => {
  const { revision } = await admin.groups.list()
  return refusal(admin.groups.delete(revision, groupId))
}
