import { randomUUID } from "node:crypto"
import { existsSync, mkdirSync, readdirSync, statSync } from "node:fs"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { connectClient } from "../lib/gateway-stack.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "agentAccountRounds",
  default: 1,
  what: "agentAccount.*: every agent lists its default; two Codex folder accounts are added, each with a private folder of its own; a retry of one add answers the same account and a taken label is refused; a rename at a stale revision is refused; a default is set and listed; after a gateway restart the accounts and their folders are still there and a folder with no row is gone",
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
  const say = (text) => failures.push(`${step}: ${text}`)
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
  const home = await accounts().add("codex", `Home ${round}`, "folder", randomUUID())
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
  await accounts().setDefault("codex", work.id)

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
        await run.stack.gateway.restart("SIGTERM", {
          whileStopped: async () => mkdirSync(orphan, { recursive: true, mode: 0o700 }),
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
}
