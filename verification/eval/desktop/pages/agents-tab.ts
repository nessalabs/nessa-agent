import { chmodSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { randomUUID } from "node:crypto"
import { join } from "node:path"
import type { Page } from "playwright"
import { repoRoot } from "../../src/capabilities.ts"
import { waitFor, type PersonClient } from "../../src/index.ts"
import { openSettingsTab, settingsPanel } from "../../src/window-settings.ts"

export const row = (page: Page, agent: string) =>
  page.locator(`${settingsPanel} [data-agent-runtime="${agent}"]`)

export const dialog = (page: Page) => page.locator(".agent-runtime-dialog")

export async function openAgentsTab(page: Page, abort: AbortSignal) {
  await openSettingsTab(page, abort, "Connections", "Agents")
}

export function rowLabel(page: Page, agent: string) {
  return row(page, agent).locator(".agent-runtime-words + *").innerText()
}

export interface FakeProgram {
  readonly path: string
  readonly temporaryPath: string
  readonly runs: () => readonly string[]
  remove(): void
}

export function fakeProgram(
  name: string,
  version: string,
  temporary: string,
  updatesTo?: string,
): FakeProgram {
  const folder = join(repoRoot, "target", "eval", "agent-programs", randomUUID())
  mkdirSync(folder, { recursive: true, mode: 0o755 })
  const log = join(folder, "runs.log")
  const path = join(folder, name)
  const says = (text: string, then = "") =>
    `#!/bin/sh\necho "$*" >> "${log}"\n${then}echo "${name} ${text}"\n`
  const next = join(folder, "next")
  const script = says(
    version,
    `if [ "$1" = update ]; then\n${
      updatesTo === undefined ? "exit 1" : `mv "${next}" "$0"\nexit 0`
    }\nfi\n`,
  )
  if (updatesTo !== undefined) {
    writeFileSync(next, says(updatesTo))
    chmodSync(next, 0o755)
  }
  writeFileSync(path, script)
  chmodSync(path, 0o755)
  const temporaryFolder = join(temporary, `agent-program-${randomUUID()}`)
  mkdirSync(temporaryFolder, { recursive: true })
  const temporaryPath = join(temporaryFolder, name)
  writeFileSync(temporaryPath, script)
  chmodSync(temporaryPath, 0o755)
  return {
    path,
    temporaryPath,
    runs: () => {
      try {
        return readFileSync(log, "utf8").split("\n").filter(Boolean)
      } catch {
        return []
      }
    },
    remove: () => {
      rmSync(folder, { recursive: true, force: true })
      rmSync(temporaryFolder, { recursive: true, force: true })
    },
  }
}

export async function typePath(page: Page, path: string) {
  const open = dialog(page)
  const typed = open.getByRole("button", { name: /Type (its|another) path/ })
  await typed.first().click()
  await open.locator(".agent-runtime-path-entry input").fill(path)
  await open.getByRole("button", { name: "Use", exact: true }).click()
}

export async function statusOf(client: PersonClient, agent: string) {
  const answer = await client.agents.listRuntimes()
  const status = answer.items.find((each) => each.agent === agent)
  if (!status) throw new Error(`the gateway lists no status for ${agent}`)
  return status
}

export async function settled(page: Page, agent: string, abort: AbortSignal) {
  await waitFor(
    () => row(page, agent).getAttribute("data-checking"),
    (checking) => checking === null,
    abort,
    `${agent}'s row to stop checking`,
  )
}

export async function updateFrom(page: Page, name: "Update" | "Refresh") {
  await page
    .locator(settingsPanel)
    .getByRole("button", { name, exact: true })
    .first()
    .click()
}
