import { existsSync, mkdirSync, renameSync, rmdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { metadataFile } from "../lib/stress-upgrade.mjs"
import { keys } from "../lib/selectors.mjs"
import {
  backToMain,
  explain,
  INSTANCE,
  leaveTerminalSettings,
} from "../lib/stress-shared.mjs"
import { openTeams } from "./teams.mjs"

export const plan = {
  knob: "groupStoresOffline",
  default: 1,
  what: "a team that owns nothing, deleted from Settings › Teams while the gateway's issue store did not open, is kept and the page says to try again; once the store opens again the same Delete goes through",
  after: 330,
}

export default async function groupStoreOfflineStep(run, step, failures) {
  const page = run.page
  const teamName = `offline-team-${step.index ?? 0}-s${run.knobs.seed}`
  const store = join(dirname(metadataFile(run.stack.gateway.directory)), "issues.sqlite3")
  const files = [store, `${store}-wal`, `${store}-shm`]
  const groups = async () => {
    const admin = await connectClient(run.stack.gateway, INSTANCE)
    try {
      return await admin.groups.list()
    } finally {
      admin.close()
    }
  }
  let teamId = null
  try {
    const admin = await connectClient(run.stack.gateway, INSTANCE)
    try {
      const listed = await admin.groups.list()
      teamId = (await admin.groups.create(listed.revision, listed.groups[0].id, teamName))
        .groupId
    } finally {
      admin.close()
    }
    await restarted(run, failures, () => {
      for (const file of files) if (existsSync(file)) renameSync(file, `${file}.aside`)
      mkdirSync(store)
    })
    if (failures.length) return
    await deleteInWindow(page, teamName)
    const refusal = page.locator(".settings-teams .teams-page > .teams-refusal")
    if (
      !(await waitFor(
        async () => (await refusal.textContent())?.includes("Try again") ?? false,
        10_000,
      ))
    )
      failures.push(
        `deleting a team while the issue store did not open shows ${JSON.stringify(
          await refusal.textContent(),
        )}, not a try again`,
      )
    if (!(await groups()).groups.some((each) => each.id === teamId))
      failures.push("the team was deleted while the issue store did not open")
    await leaveTerminalSettings(page)
    await restarted(run, failures, () => {
      rmdirSync(store)
      for (const file of files)
        if (existsSync(`${file}.aside`)) renameSync(`${file}.aside`, file)
    })
    if (failures.length) return
    await deleteInWindow(page, teamName)
    if (
      !(await waitFor(
        async () => !(await groups()).groups.some((each) => each.id === teamId),
        10_000,
      ))
    )
      failures.push("the team that owns nothing stayed once every store opened again")
    else teamId = null
  } catch (error) {
    failures.push(`the store offline check failed: ${explain(error)}`)
  } finally {
    if (existsSync(`${store}.aside`) || !existsSync(store)) {
      failures.push("the issue store was left aside")
    }
    await page.keyboard.press(keys.escape).catch(() => {})
    await leaveTerminalSettings(page).catch(() => {})
    if (teamId) {
      const admin = await connectClient(run.stack.gateway, INSTANCE).catch(() => null)
      if (admin) {
        const { revision } = await admin.groups.list().catch(() => ({ revision: 0 }))
        await admin.groups.delete(revision, teamId).catch(() => {})
        admin.close()
      }
    }
    await backToMain(run)
  }
}

async function restarted(run, failures, whileStopped) {
  await run.exclusive(async () => {
    await run.restartConsole.during(run.opened, async () => {
      const count = failures.length
      const old = run.client
      run.restarts += 1
      await run.stack.gateway.restart("SIGTERM", whileStopped)
      old.close()
      run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
      if (!(await run.restartConsole.readable(30_000)))
        failures.push("the window did not reconnect after the gateway restarted")
      return failures.length === count
    })
  })
}

async function deleteInWindow(page, teamName) {
  await openTeams(page)
  await page
    .locator(".settings-teams .teams-list")
    .getByText(teamName, { exact: true })
    .click({ timeout: 15_000 })
  await page
    .locator(".settings-teams .teams-title", { hasText: teamName })
    .waitFor({ timeout: 10_000 })
  await page.getByRole("button", { name: "Team actions" }).click()
  await page.getByRole("menuitem", { name: "Delete team…" }).click()
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Delete", exact: true })
    .click({ timeout: 10_000 })
}
