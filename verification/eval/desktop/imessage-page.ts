import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator } from "playwright"
import { type CheckContext, waitFor } from "../src/index.ts"
import { openedPackage, sentPackage } from "../src/client-steps.ts"
import { activity } from "./apps.ts"
import { madeUpMac } from "./text-messages.ts"

const APP = "imessage"
const MIA = { first: "Mia", last: "Chen", number: "+16045550142" }
const SAM = "+17785550117"
const LONG_AGO = "+14165550199"
const LOVED = 2000
const TAKEN_BACK = 3000
const ago = (minutes: number) => new Date(Date.UTC(2026, 11, 30, 17) - minutes * 60_000)

const rect = async (shown: Locator) => {
  const box = await shown.boundingBox()
  assert.ok(box, "it is on the screen")
  return { ...box, right: box.x + box.width, bottom: box.y + box.height }
}

export async function imessagePageActs(
  engine: "chromium" | "webkit",
  { world, people, abort }: CheckContext,
): Promise<void> {
  const others = Array.from({ length: 110 }, (_, at) => ({
    id: `other-${at}`,
    text: "Hello",
    at: ago(1000 + at),
    number: `+1250555${String(1000 + at)}`,
  }))
  const mac = madeUpMac(MIA, [
    { id: "o1", text: "Happy new year", at: ago(900_000), number: LONG_AGO },
    ...others,
    { id: "s1", text: "The parcel is here", at: ago(300), number: SAM, unread: true },
    { id: "m1", text: "Dinner on Friday?", at: ago(200) },
    { id: "m2", text: "Yes, at seven", at: ago(20), fromMe: true },
    { id: "m3", text: "", at: ago(10), reacts: { type: LOVED, to: "m2" } },
  ])
  try {
    await world.server.restart({ env: mac.env })
    const owner = await people.owner.app()
    const shipped = (await owner.plugins.listCatalog()).items.find(
      ({ pluginId }) => pluginId === APP,
    )
    assert.ok(shipped, "iMessage ships with Nessa")
    const bundled = await openedPackage(
      owner,
      owner.plugins.getCatalogPackage({ pluginId: APP, digest: shipped.digest }),
    )
    await owner.plugins.install(
      {
        transfer: await sentPackage(owner, bundled.package),
        reviewedDigest: shipped.digest,
        turnedOff: [],
      },
      { requestId: randomUUID() },
    )
    await waitFor(
      () => activity(owner, APP),
      (app) => app?.setup?.step === "live",
      abort,
      "iMessage to be set up",
    )
    await owner.plugins.setPinned(
      { pluginId: APP, sidebar: true },
      { requestId: randomUUID() },
    )
    const { page } = await people.owner.window(engine, { host: "desktop" })
    await page.setViewportSize({ width: 1400, height: 860 })
    await page.locator(".sidebar-mounted-app").filter({ hasText: "iMessage" }).click()
    const app = page
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")

    const mine = app.locator('[data-message="m2"] .bubble')
    await mine.waitFor()
    const list = app.getByRole("navigation", { name: "Conversations" })
    const talk = app.locator(".talk")
    const row = (number: string) => app.locator(`[data-talk="any;-;${number}"]`)
    assert.equal(await row(MIA.number).getAttribute("aria-current"), "true")
    const [side, beside] = [await rect(list), await rect(talk)]
    assert.ok(side.right <= beside.x, "the talks stand beside the open one")
    assert.ok(
      side.height > beside.height - 20,
      `the list is as high as the page: ${side.height} of ${beside.height}`,
    )
    const theirs = await rect(app.locator('[data-message="m1"] .bubble'))
    const own = await rect(mine)
    assert.ok(theirs.x - beside.x < 40, "theirs stands at the left")
    assert.ok(beside.right - own.right < 40, "mine stands at the right")
    assert.ok(theirs.y - beside.y < 200, `messages start at the top: ${theirs.y}`)
    const heart = app.getByRole("img", { name: "Mia Chen: Loved a message" })
    const badge = await rect(heart)
    assert.ok(
      badge.y < own.y && badge.bottom > own.y - 4 && Math.abs(badge.x - own.x) < 24,
      "the reaction sits on the corner of its message",
    )
    assert.match(await row(SAM).innerText(), /The parcel is here/)

    const search = app.getByRole("searchbox", { name: "Search conversations" })
    const look = () =>
      search.evaluate((field) => {
        const box = field.parentElement
        return {
          focused: document.activeElement === field && document.hasFocus(),
          ring: box ? getComputedStyle(box).boxShadow : "none",
        }
      })
    assert.deepEqual(await look(), { focused: false, ring: "none" })
    await search.click()
    const active = await look()
    assert.ok(active.focused && active.ring !== "none", "the search box shows the click")
    await search.pressSequentially("0117")
    await row(MIA.number).waitFor({ state: "detached" })
    assert.equal(await row(SAM).count(), 1)
    await search.fill("")
    await row(MIA.number).waitFor()
    assert.equal(await row(LONG_AGO).count(), 0, "the list ends before the oldest talk")
    await search.fill("416 555")
    await row(LONG_AGO).click()
    await app.locator('[data-message="o1"]').waitFor()
    assert.equal(await app.locator(".talk h1").innerText(), LONG_AGO)
    await row(LONG_AGO).waitFor()
    await search.fill("")
    await row(MIA.number).click()
    await mine.waitFor()

    mac.say({ id: "m4", text: "", at: ago(5), reacts: { type: TAKEN_BACK, to: "m2" } })
    mac.say({ id: "m5", text: "See you there", at: ago(4) })
    await app.locator("main").evaluate(() => window.dispatchEvent(new Event("focus")))
    await app.locator('[data-message="m5"]').waitFor()
    assert.equal(await heart.count(), 0, "a reaction taken back is gone")

    await page.setViewportSize({ width: 700, height: 860 })
    await list.waitFor({ state: "hidden" })
    const alone = await rect(talk)
    assert.ok(alone.width <= 620, `the page is narrow: ${alone.width}`)
    await app.getByRole("button", { name: "Back" }).click()
    await list.waitFor()
    await talk.waitFor({ state: "hidden" })
    await row(SAM).click()
    await app.locator('[data-message="s1"]').waitFor()
    await list.waitFor({ state: "hidden" })
  } finally {
    mac.remove()
  }
}
