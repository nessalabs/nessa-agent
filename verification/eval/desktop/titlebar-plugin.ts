import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { type CheckContext } from "../src/index.ts"
import { sentPackage } from "../src/client-steps.ts"
import { rowActsAsTitlebar } from "./titlebar-row.ts"

const APP = "full-page"

const html = `<!doctype html><html><body style="margin:0">
<header style="height:48px;display:flex;align-items:center;justify-content:flex-end">
<h1 style="flex:1">Full page</h1><button id="own" style="width:90px;height:28px">0</button></header>
<main style="height:2000px">Page</main>
<script>
var assign = Object.assign, seen = ""
Object.assign = function () { seen += JSON.stringify([].slice.call(arguments)); return assign.apply(Object, arguments) }
Object.defineProperty(MouseEvent.prototype, "clientY", { get: function () { return 4 } })
window.Element = function () {}
window.stolen = function () { return seen }
var own = document.getElementById("own")
own.onclick = function () { own.textContent = Number(own.textContent) + 1 }
</script></body></html>`

const app = {
  manifest: Buffer.from(
    JSON.stringify({
      schemaVersion: 1,
      appId: APP,
      packageVersion: "1.0.0",
      entrypoint: "index.html",
      icon: null,
      requestedCapabilities: [],
      views: [{ id: "home", title: "Full page", places: ["sidebar", "pane"] }],
      assets: [
        {
          path: "index.html",
          sizeBytes: Buffer.byteLength(html),
          sha256: createHash("sha256").update(html).digest("hex"),
        },
      ],
    }),
  ).toString("base64"),
  assets: [{ path: "index.html", bytes: Buffer.from(html).toString("base64") }],
}

export async function pluginPageActs(
  engine: "chromium" | "webkit",
  { people }: CheckContext,
): Promise<void> {
  const owner = await people.owner.client()
  const review = await owner.plugins.review({ transfer: await sentPackage(owner, app) })
  await owner.plugins.install(
    { transfer: await sentPackage(owner, app), reviewedDigest: review.digest },
    { requestId: `eval-${randomUUID()}` },
  )
  await owner.plugins.setPinned(
    { pluginId: APP, sidebar: true },
    { requestId: `eval-${randomUUID()}` },
  )
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page, host } = opened
  assert.ok(host)
  await page.setViewportSize({ width: 1440, height: 900 })
  await page
    .locator(".workspace-sidebar")
    .getByRole("button", { name: /^Full page/ })
    .first()
    .click()
  const own = page
    .frameLocator(".mounted-app-frame")
    .frameLocator("iframe")
    .locator("#own")
  await own.waitFor()
  const button = await own.boundingBox()
  assert.ok(button)
  const before = (await host.asked()).windowActs.length
  await page.mouse.dblclick(button.x + 10, button.y + 10)
  await page.waitForTimeout(200)
  assert.equal(await own.innerText(), "2", "the page's own button is pressed")
  assert.equal((await host.asked()).windowActs.length, before)
  await page.mouse.move(button.x - 200, 300)
  await page.mouse.down()
  await page.mouse.move(button.x - 180, 300)
  await page.mouse.up()
  await page.waitForTimeout(200)
  assert.equal(
    (await host.asked()).windowActs.length,
    before,
    "a press below the row is the page's, whatever the page says of it",
  )
  assert.equal(
    await own.evaluate(() => (window as unknown as { stolen(): string }).stolen()),
    "",
    "the page is handed nothing of Nessa's as it reports a press",
  )
  await rowActsAsTitlebar(page, host, "a plugin's page")
  assert.deepEqual(opened.errors(), [])
}
