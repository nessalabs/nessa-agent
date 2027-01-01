import assert from "node:assert/strict"
import { mkdtempSync, realpathSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import type { CheckContext, WindowEngine } from "../src/api.ts"
import { everyProject } from "../src/client-steps.ts"
import { newProjectOpen } from "./pages/covers.ts"
import { chooseTypedFolder } from "./pages/folder-window.ts"
import { fillNewProject, openNewProject, pickProjectFolder } from "./pages/new-project.ts"

const WAIT_MS = 10_000

export async function newProjectIsMade(
  engine: WindowEngine,
  { world, people, abort }: Pick<CheckContext, "world" | "people" | "abort">,
): Promise<void> {
  const client = await people.owner.app()
  const window = await people.owner.window(engine)
  const page = window.page
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "nessa-eval-new-project-")))
  const name = `made-${world.id}`
  try {
    assert.deepEqual(await newProjectOpen(page, abort), [])

    const dialog = await openNewProject(page, WAIT_MS)
    await fillNewProject(dialog, { name, notes: "https://example.com/brief" }, WAIT_MS)

    const where = dialog.locator(".new-project-where")
    await where.focus()
    await page.keyboard.press("Enter")
    await page.getByRole("menuitemradio").first().waitFor({ timeout: WAIT_MS })
    await page.keyboard.press("ControlOrMeta+Enter")
    await page.getByRole("menu").waitFor({ state: "detached", timeout: WAIT_MS })
    assert.equal(await dialog.count(), 1, "picking in a menu does not make the project")

    await pickProjectFolder(page, dialog, "Choose a folder…", WAIT_MS)
    await chooseTypedFolder(page, folder, WAIT_MS)
    assert.equal(await where.innerText(), `Works in ${basename(folder)}`)
    const row = await dialog.locator(".new-project-options").evaluate((each) => ({
      needs: each.scrollWidth,
      has: each.clientWidth,
    }))
    assert.ok(row.needs <= row.has, `the menus fit: ${JSON.stringify(row)}`)

    await dialog
      .getByRole("button", { name: /^Create project/ })
      .click({ timeout: WAIT_MS })
    await dialog.waitFor({ state: "detached", timeout: WAIT_MS })
    const made = (await everyProject(client)).channels.find((each) => each.name === name)
    assert.ok(made, `the gateway lists ${name}`)
    assert.equal(realpathSync(made.folder), folder)
    assert.deepEqual(window.errors(), [])
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}
