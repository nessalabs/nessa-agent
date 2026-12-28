import assert from "node:assert/strict"
import { statSync } from "node:fs"
import { story, waitFor } from "../../src/index.ts"
import { appWorld, openPagePlugin } from "../apps.ts"

const html = `<!doctype html><html><body>
<button id="folder">Pick a folder</button><button id="model">Pick a model</button><button id="twice">Pick twice</button><output id="said"></output>
<script>
const say = (text) => { document.getElementById("said").textContent = text }
const pick = (ask) => nessa.pick(ask).then((picked) => say(JSON.stringify(picked)), (cause) => say(nessa.refusal(cause)))
document.getElementById("folder").onclick = () => pick({ kind: "folder", asks: "Where is the code?" })
document.getElementById("model").onclick = () => pick({ kind: "model" })
document.getElementById("twice").onclick = () => { setTimeout(() => pick({ kind: "folder" }), 0); pick({ kind: "folder" }) }
</script></body></html>`

export default story(
  {
    rule: "APPPICK-001",
    scenario: "chooses-in-the-window",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    const app = await openPagePlugin(owner, page, {
      appId: "code-finder",
      title: "Code finder",
      html,
      rights: [],
    })
    const said = (wanted: RegExp, what: string) =>
      waitFor(
        () => app.locator("#said").textContent(),
        (text) => wanted.test(text ?? ""),
        abort,
        what,
      )
    const folders = page.locator("[data-folder-window]")

    await app.getByRole("button", { name: "Pick a folder" }).click()
    await folders.waitFor({ state: "visible" })
    await page
      .getByRole("dialog", { name: "Where is the code?" })
      .waitFor({ state: "visible" })
    await folders.getByRole("button", { name: "New folder" }).click()
    await folders
      .getByRole("textbox", { name: "Name of the new folder" })
      .waitFor({ state: "visible" })
    await page.keyboard.type("Speed")
    await page.keyboard.press("Enter")
    await folders
      .getByRole("option", { name: "Speed", selected: true })
      .waitFor({ state: "visible" })
    await folders.getByRole("button", { name: "Choose" }).click()
    await folders.waitFor({ state: "detached" })
    const chosen = JSON.parse(
      (await said(/^\{/, "APPPICK-001: the page to be told the folder")) ?? "",
    ) as { machine: string; path: string }
    assert.equal(chosen.machine, "local")
    assert.match(chosen.path, /[\\/]Speed$/)
    assert.ok(statSync(chosen.path).isDirectory(), "APPPICK-005: the folder is there")

    await app.getByRole("button", { name: "Pick twice" }).click()
    await said(
      /^(app_pick_open|not_focused)$/,
      "APPPICK-002: a second ask to be refused while the first is open",
    )
    await folders.waitFor({ state: "visible" })
    await page.keyboard.press("Escape")
    await said(/^null$/, "APPPICK-001: the page to be told nothing was chosen")

    await app.getByRole("button", { name: "Pick a model" }).click()
    const models = page.locator('[data-slot="model-level-picker"]')
    await models.locator('[data-slot="model-level-picker-row"]').first().click()
    await models.waitFor({ state: "detached" })
    await said(
      /^\{"provider":"[^"]+","modelId":"[^"]+","name":"[^"]+","agent":"[^"]+"/,
      "APPPICK-001: the page to be told the model",
    )
    assert.deepEqual(opened.errors(), [])
  },
)
