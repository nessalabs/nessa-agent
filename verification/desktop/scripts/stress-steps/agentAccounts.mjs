import { execFileSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { existsSync, mkdirSync, readdirSync, statSync } from "node:fs"
import { isAbsolute, join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { setTimeout as sleep } from "node:timers/promises"
import {
  CHILD_OUTLIVES_INPUT,
  STRESS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { connectClient } from "../lib/gateway-stack.mjs"
import { INSTANCE, explain, prompt, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "agentAccountRounds",
  default: 1,
  what: "agentAccount.*: every agent lists its default; two Codex folder accounts are added, each with a private folder of its own; a retry of one add answers the same account, even after a rename, a reused add id with another label and a taken label are refused; a rename at a stale revision is refused; a default is set and listed; a Claude API key account takes its key at the revision read (or, on a gateway with no keychain, answers account_store_unavailable and is left unchanged), a retry answers the same account, the key is never answered back, and a folder account takes no key; a folder account's sign-in is the agent's own login program pointed at that account's folder (or agent_not_installed on a gateway with no installed program), and default and an API key account are refused one; after the restart a folder account and the API key account are removed: answered removing at the next revision (a retry answers the same, or account_not_found once it is gone), then no longer listed and their folders gone, while default and a stale revision are refused; a chat's harness is admitted with a process record naming its group; after the gateway is killed and started again the accounts and their folders are still there, a folder with no row is gone, and the harness the killed gateway left is ended and its record deleted",
  after: 904,
}

/** The `accounts` directory the registry keeps under the gateway's data. */
function accountsRoot(directory) {
  const pending = [directory]
  while (pending.length) {
    const next = pending.pop()
    let entries
    try {
      entries = readdirSync(next, { withFileTypes: true })
    } catch {
      continue
    }
    for (const entry of entries) {
      if (!entry.isDirectory()) continue
      const path = join(next, entry.name)
      if (entry.name === "accounts" && existsSync(join(next, "agent-accounts")))
        return path
      pending.push(path)
    }
  }
  return undefined
}

/** The process records the registry keeps, as the store has them now. */
function processRecords(directory) {
  const path = join(directory, "agent-accounts", "agent-accounts.sqlite3")
  const pending = [directory]
  let found = existsSync(path) ? path : undefined
  while (!found && pending.length) {
    const next = pending.pop()
    let entries
    try {
      entries = readdirSync(next, { withFileTypes: true })
    } catch {
      continue
    }
    for (const entry of entries) {
      if (!entry.isDirectory()) continue
      const candidate = join(next, entry.name, "agent-accounts", "agent-accounts.sqlite3")
      if (existsSync(candidate)) found = candidate
      else pending.push(join(next, entry.name))
    }
  }
  if (!found) return undefined
  const database = new DatabaseSync(found, { readOnly: true, timeout: 5_000 })
  try {
    return database
      .prepare(
        "SELECT gateway_run AS run, process_group AS grp, purpose FROM agent_account_processes",
      )
      .all()
  } finally {
    database.close()
  }
}

/**
 * Whether any process of `group` still runs. A process that has exited but
 * that nobody has reaped yet (its parent was the killed gateway) is not
 * running, so `ps` is asked rather than a signal, which reaches it too.
 */
function groupRuns(group) {
  const listed = execFileSync("ps", ["-A", "-o", "pgid=,stat="], { encoding: "utf8" })
  return listed
    .split("\n")
    .map((line) => line.trim().split(/\s+/))
    .some(([pgid, stat]) => Number(pgid) === group && stat && !stat.startsWith("Z"))
}

const refused = async (call) => {
  try {
    await call()
    return "answered"
  } catch (error) {
    return error?.code ?? String(error)
  }
}

/**
 * agentAccounts: the account registry on the wire, and its folders on disk
 * across a restart (the start sweep).
 */
export default async function agentAccountsStep(run, step, failures) {
  const say = (text) => failures.push(text)
  const accounts = () => run.client.agentAccounts
  const listed = await accounts().list()
  const agents = (await run.client.agents.describe()).agents.map((agent) => agent.name)
  for (const agent of agents)
    if (!listed.accounts.some((row) => row.agent === agent && row.id === "default"))
      say(`agentAccount.list has no default for ${agent}`)
  const round = randomUUID().slice(0, 8)
  const attempt = randomUUID()
  const work = await accounts().add("codex", `Work ${round}`, "folder", attempt)
  const retry = await accounts().add("codex", `Work ${round}`, "folder", attempt)
  if (retry.id !== work.id) say(`a retry of one add made a second account`)
  const homeAttempt = randomUUID()
  const home = await accounts().add("codex", `Home ${round}`, "folder", homeAttempt)
  if (home.id === work.id) say(`two adds answered one account`)
  const taken = await refused(() =>
    accounts().add("codex", `Work ${round}`, "folder", randomUUID()),
  )
  if (taken !== "label_taken") say(`a taken label was answered ${taken}`)
  const renamed = await accounts().rename(
    "codex",
    home.id,
    `Personal ${round}`,
    home.revision,
  )
  if (renamed.revision !== home.revision + 1) say(`a rename did not move the revision`)
  const stale = await refused(() =>
    accounts().rename("codex", home.id, `Old ${round}`, home.revision),
  )
  if (stale !== "revision_conflict")
    say(`a rename at a stale revision was answered ${stale}`)
  const late = await accounts().add("codex", `Home ${round}`, "folder", homeAttempt)
  if (late.id !== home.id || late.label !== `Personal ${round}`)
    say(`a retry after a rename did not answer the renamed account`)
  const reused = await refused(() =>
    accounts().add("codex", `Personal ${round}`, "folder", homeAttempt),
  )
  if (reused !== "invalid_request")
    say(`an add id reused for another label was answered ${reused}`)
  await accounts().setDefault("codex", work.id)

  const keyAccount = await accounts().add(
    "claude",
    `Key ${round}`,
    "apiKey",
    randomUUID(),
  )
  if (keyAccount.keySet) say(`a new API key account says it has a key`)
  const keyAttempt = randomUUID()
  const secret = `sk-stress-${round}`
  let keyed
  try {
    keyed = await accounts().setKey(
      "claude",
      keyAccount.id,
      secret,
      keyAccount.revision,
      keyAttempt,
    )
  } catch (error) {
    if (error?.code !== "account_store_unavailable")
      say(`setting a key was answered ${error?.code ?? error}`)
  }
  if (keyed) {
    if (!keyed.keySet || keyed.revision !== keyAccount.revision + 1)
      say(`a set key did not mark the account and move its revision`)
    if (JSON.stringify(keyed).includes(secret))
      say(`agentAccount.setKey answered the key back`)
    const again = await accounts().setKey(
      "claude",
      keyAccount.id,
      secret,
      keyAccount.revision,
      keyAttempt,
    )
    if (again.revision !== keyed.revision)
      say(`a retry of one key change changed it again`)
  } else {
    const row = (await accounts().list()).accounts.find((one) => one.id === keyAccount.id)
    if (row?.keySet || row?.revision !== keyAccount.revision)
      say(`a key this gateway could not keep still changed the account`)
  }
  const otherKey = await refused(() =>
    accounts().setKey(
      "claude",
      keyAccount.id,
      `${secret}-other`,
      keyAccount.revision,
      keyAttempt,
    ),
  )
  if (keyed && otherKey !== "invalid_request")
    say(`a key change id reused for another key was answered ${otherKey}`)
  const onFolder = await refused(() =>
    accounts().setKey("codex", work.id, secret, work.revision, randomUUID()),
  )
  if (onFolder !== "invalid_request")
    say(`a key for a folder account was answered ${onFolder}`)

  const root = accountsRoot(run.stack.gateway.directory)
  if (!root) {
    say(`no accounts folder under the gateway's data`)
    return
  }
  for (const made of [work, home]) {
    const path = join(root, "codex", made.id)
    if (!existsSync(path)) say(`${made.id} has no folder`)
    else if ((statSync(path).mode & 0o777) !== 0o700)
      say(`${made.id}'s folder is not private to this user`)
  }
  let signIn
  try {
    signIn = await accounts().signInCommand("codex", work.id)
  } catch (error) {
    if (error?.code !== "agent_not_installed")
      say(`a folder account's sign-in was answered ${error?.code ?? error}`)
  }
  if (signIn) {
    if (!isAbsolute(signIn.program))
      say(`the sign-in program ${signIn.program} is not absolute`)
    if (JSON.stringify(signIn.args) !== JSON.stringify(["login"]))
      say(`the sign-in ran ${JSON.stringify(signIn.args)}, not the agent's own login`)
    const home = signIn.environment.find((variable) => variable.name === "CODEX_HOME")
    if (signIn.environment.length !== 1 || home?.value !== join(root, "codex", work.id))
      say(`the sign-in does not point the agent at the account's own folder`)
  }
  for (const [agent, id, code] of [
    ["codex", "default", "forbidden"],
    ["claude", keyAccount.id, "invalid_request"],
  ]) {
    const answered = await refused(() => accounts().signInCommand(agent, id))
    if (answered !== code) say(`a sign-in for ${agent} ${id} was answered ${answered}`)
  }
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, ` account lease ${CHILD_OUTLIVES_INPUT}`)
  try {
    await run.client.conversation.create({ conversationId, agent: run.stack.agent })
    run.checked.push(conversationId)
    await run.client.conversation.submit(
      run.client.conversation.prepare(conversationId, first),
    )
    await settled(run, conversationId, new Set(), first, "completed", failures)
  } catch (error) {
    say(`a chat to hold a harness was refused: ${explain(error)}`)
  }
  const records = processRecords(run.stack.gateway.directory) ?? []
  const held = records.filter((record) => record.grp && groupRuns(record.grp))
  if (!held.length) say(`no running harness has a process record naming its group`)
  const oldRun = held[0]?.run
  let survived = []
  const orphan = join(root, "codex", "acct_zzzzzzzzzz")
  await run.exclusive(async () => {
    await run.restartConsole.during(run.opened, async () => {
      let stop = () => {}
      const recovered = new Promise((resolve) => {
        const onSocket = (socket) => {
          if (!socket.url().endsWith("/session")) return
          const received = () => resolve(true)
          stop = () => {
            socket.off("framereceived", received)
            run.page.off("websocket", onSocket)
          }
          socket.once("framereceived", received)
        }
        run.page.on("websocket", onSocket)
        stop = () => run.page.off("websocket", onSocket)
      })
      const old = run.client
      run.restarts += 1
      try {
        await run.stack.gateway.restart("SIGKILL", {
          whileStopped: async () => {
            mkdirSync(orphan, { recursive: true, mode: 0o700 })
            survived = held.map((record) => record.grp).filter(groupRuns)
          },
        })
        old.close()
        run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
        const back = await Promise.race([recovered, sleep(60_000).then(() => false)])
        if (!back) say(`the window did not come back after the restart`)
        return back
      } finally {
        stop()
      }
    })
  })
  if (existsSync(orphan)) say(`the start sweep kept a folder with no account`)
  if (held.length && !survived.length)
    say(`no harness process outlived the killed gateway, so the start had nothing to end`)
  for (const group of survived)
    if (groupRuns(group))
      say(`a harness the killed gateway left (group ${group}) still runs after the start`)
  if (
    oldRun &&
    (processRecords(run.stack.gateway.directory) ?? []).some((r) => r.run === oldRun)
  )
    say(`a process record from the killed gateway run is still there`)
  const after = (await accounts().list()).accounts
  const mine = after.filter((row) => row.id === work.id || row.id === home.id)
  if (mine.length !== 2) say(`the accounts did not survive the restart`)
  if (!after.find((row) => row.id === work.id)?.isDefault)
    say(`the default did not survive the restart`)
  if (after.find((row) => row.id === home.id)?.label !== `Personal ${round}`)
    say(`the rename did not survive the restart`)
  for (const made of [work, home])
    if (!existsSync(join(root, "codex", made.id)))
      say(`the start sweep deleted ${made.id}'s folder`)

  const current = after.find((row) => row.id === home.id)
  for (const [agent, id, revision, code] of [
    ["codex", "default", 0, "forbidden"],
    ["codex", home.id, (current?.revision ?? 0) + 7, "revision_conflict"],
  ]) {
    const answered = await refused(() => accounts().remove(agent, id, revision))
    if (answered !== code) say(`removing ${agent} ${id} was answered ${answered}`)
  }
  const removed = []
  for (const row of [current, after.find((one) => one.id === keyAccount.id)]) {
    if (!row) continue
    const removing = await accounts().remove(row.agent, row.id, row.revision)
    if (removing.state !== "removing" || removing.revision !== row.revision + 1)
      say(`a removal was answered ${removing.state} at revision ${removing.revision}`)
    let again
    try {
      again = await accounts().remove(row.agent, row.id, row.revision)
    } catch (error) {
      if (error?.code !== "account_not_found")
        say(`a retried removal was answered ${error?.code ?? error}`)
    }
    if (again && again.id !== row.id) say(`a retried removal answered another account`)
    removed.push(row)
  }
  for (let look = 0; look < 100; look += 1) {
    const listed = (await accounts().list()).accounts
    if (!removed.some((row) => listed.some((one) => one.id === row.id))) break
    await sleep(100)
  }
  const left = (await accounts().list()).accounts
  for (const row of removed) {
    if (left.some((one) => one.id === row.id))
      say(`${row.id} is still listed after its removal`)
    if (existsSync(join(root, row.agent, row.id)))
      say(`${row.id}'s folder outlived its removal`)
  }
  if (!left.some((one) => one.id === work.id)) say(`removing one account removed another`)
}
