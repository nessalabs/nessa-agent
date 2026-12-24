import assert from "node:assert/strict"
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import type { Page } from "playwright"
import { story, waitFor } from "../../src/index.ts"
import { systemProcesses } from "../../src/process.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { activity, AGENT, appWorld } from "../apps.ts"
import { answerSetup, hostWindow, openAppsSettings, settledApps } from "../pages/apps.ts"
import { MAC_USER_AGENT } from "../pages/workspace.ts"

const PLUGIN = "quick-ask"
const FROM_FOLDER = "App from a folder…"
const SHOWN = "Show in the sidebar"
const GUIDE = resolve(import.meta.dirname, "../../../../docs/guides/your-first-plugin.md")

async function guide() {
  const page = await readFile(GUIDE, "utf8")
  for (const label of ["Add", FROM_FOLDER, SHOWN, "Set up", "Update"])
    assert.ok(page.includes(`**${label}**`), `the guide names ${label}`)
  const blocks = [...page.matchAll(/^```(\w+) ?(.*)\n([\s\S]*?)^```$/gm)]
  const block = (kind: string, name: string) => {
    const [found, ...more] = blocks.filter(
      ([, language, title]) => language === kind && title === name,
    )
    assert.ok(found?.[3] && more.length === 0, `one ${kind} block "${name}"`)
    return found[3]
  }
  return { block }
}

async function packed(folder: string, command: string) {
  const [program, ...args] = command.trim().split(" ")
  assert.equal(program, "node")
  const { code } = await systemProcesses().spawn({
    command: process.execPath,
    args,
    env: {},
    cwd: folder,
    tag: "plugin-guide",
  }).exited
  assert.equal(code, 0, `${command} works`)
  const manifest = await readFile(join(folder, "manifest.json"))
  const { assets } = JSON.parse(manifest.toString()) as { assets: { path: string }[] }
  return {
    manifest: manifest.toString("base64"),
    assets: await Promise.all(
      assets.map(async ({ path }) => ({
        path,
        bytes: (await readFile(join(folder, path))).toString("base64"),
      })),
    ),
  }
}

async function addFolder(page: Page) {
  await page.getByRole("button", { name: "Add", exact: true }).click()
  await page.getByRole("menuitem", { name: FROM_FOLDER }).click()
}

export default story(
  {
    rule: "PLUGIN-024",
    scenario: "guide-from-an-empty-folder",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const { block } = await guide()
    const pack = block("sh", "")
    const folder = await mkdtemp(join(tmpdir(), "first-plugin-"))
    try {
      for (const [kind, name] of [
        ["html", "index.html"],
        ["json", "manifest.json"],
        ["js", "pack.mjs"],
      ] as const)
        await writeFile(join(folder, name), block(kind, name))
      const owner = await people.owner.app()
      const { window, host } = await hostWindow(people.owner, abort, {
        userAgent: MAC_USER_AGENT,
      })
      const { page } = window
      const app = page
        .frameLocator(`iframe[data-mounted-app-frame="${PLUGIN}"]`)
        .frameLocator("iframe")
      const setUp = async (version: string, button: string) => {
        await host.queuePicks({ appFolders: [await packed(folder, pack)] })
        await addFolder(page)
        await page.getByRole("button", { name: button, exact: true }).waitFor()
        await answerSetup(page, abort, PLUGIN, true)
        await waitFor(
          () => activity(owner, PLUGIN),
          (found) => found?.setup?.step === "live" && found.packageVersion === version,
          abort,
          `version ${version} to be set up`,
        )
        await settledApps(page, abort, "Adding the folder")
        await closeSettings(page, abort)
        await page
          .locator(".sidebar-mounted-app")
          .filter({ hasText: "Quick ask" })
          .click()
      }
      const ask = async (question: string, answer: string) => {
        await world.agent(AGENT).queueTurn({
          steps: [{ do: "text", chunks: [answer] }, { do: "end" }],
        })
        await app.getByLabel("Question").fill(question)
        await app.getByRole("button", { name: "Ask" }).click()
        await waitFor(
          () => app.getByRole("status").textContent(),
          (said) => said === answer,
          abort,
          `the page to show ${JSON.stringify(answer)}`,
        )
      }

      await setUp("0.1.0", "Set up")
      await ask("What is a plugin?", "A page inside Nessa.")
      const project = (await activity(owner, PLUGIN))?.setup?.projectId
      const chats = async () =>
        (await owner.sessions.list({})).items.filter(
          ({ projectId }) => projectId === project,
        ).length
      assert.equal(await chats(), 1, "the chat is in the plugin's own project")

      const index = join(folder, "index.html")
      const written = await readFile(index, "utf8")
      const added = block("html", "index.html before </body>")
      await writeFile(
        index,
        written.replace("</body>", () => `${added}</body>`),
      )
      await writeFile(
        join(folder, "manifest.json"),
        block("json", "manifest.json after the change"),
      )
      await page.getByRole("button", { name: "Library", exact: true }).click()
      await openAppsSettings(page, abort)
      await setUp("0.2.0", "Update")
      assert.equal(await chats(), 1, "the update keeps the chats")
      await ask("What does it remember?", "Your last question.")
      await page.reload()
      await page.locator(".sidebar-mounted-app").filter({ hasText: "Quick ask" }).click()
      await waitFor(
        () => app.getByLabel("Question").inputValue(),
        (value) => value === "What does it remember?",
        abort,
        "the page to remember the last question",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await rm(folder, { recursive: true, force: true })
    }
  },
)
