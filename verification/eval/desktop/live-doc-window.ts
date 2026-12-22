import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"

export async function liveDocWindow(
  engine: "chromium" | "webkit",
  { people, abort }: CheckContext,
) {
  const base = await people.owner.window(engine, { host: "desktop" })
  const page = await base.page.context().newPage()
  const errors: string[] = []
  page.on("pageerror", (error) => errors.push(error.message))
  const body = page.locator("[data-artifact-live]")
  const content = page.locator(".nessa-document-content")
  const edit = page.locator('[data-artifact-action="edit"]')
  const open = async (liveDoc: string, shown: string) => {
    await page.goto(
      new URL(`/desktop.html?cloud=doc-live&liveDoc=${liveDoc}`, base.page.url()).href,
    )
    await page.locator('[data-artifact-chip]:has-text("Lisbon notes")').first().click()
    await waitFor(
      () => body.getAttribute("data-artifact-live"),
      (at) => at === shown,
      abort,
      `${liveDoc} to be ${shown}`,
    )
  }
  const type = async (words: string) => {
    await edit.click()
    await waitFor(
      () => content.getAttribute("contenteditable"),
      (editable) => editable === "true",
      abort,
      "the text to take typing",
    )
    await content.locator("p").first().click()
    await page.keyboard.press("End")
    await page.keyboard.type(words)
    assert.ok((await content.textContent())?.includes(words), `"${words}" is typed`)
  }

  try {
    await page.setViewportSize({ width: 1440, height: 900 })

    await open("together", "shared")
    await page.getByRole("button", { name: "5 others are here" }).click()
    const list = page.getByRole("menu")
    for (const name of ["Maya", "Rita", "Tom", "Claude", "Jonas"])
      await list.getByText(name, { exact: true }).waitFor()
    await page.keyboard.press("Escape")
    await list.waitFor({ state: "detached" })
    await type(" Four of us agreed.")
    await edit.click()
    await waitFor(
      () => content.getAttribute("contenteditable"),
      (editable) => editable !== "true",
      abort,
      "the text to be for reading again",
    )
    assert.ok((await content.textContent())?.includes("Four of us agreed."))

    await open("alone", "shared")
    assert.equal(await page.locator("[data-artifact-people]").count(), 0)
    await content.locator("h1").click()
    await type(" Just me.")

    await open("reading", "shared")
    assert.equal(await edit.count(), 0, "someone who can only read has no Edit")
    assert.notEqual(await content.getAttribute("contenteditable"), "true")

    await open("away", "shared")
    await page.getByText("Reconnecting…", { exact: true }).waitFor()
    await type(" Typed on the train.")

    await open("closed", "over")
    await page.getByText("You can’t open this document any more.").waitFor()
    assert.equal(await content.count(), 0, "none of its text stays")
    for (const action of ["edit", "publish", "share", "comments"])
      assert.equal(await page.locator(`[data-artifact-action="${action}"]`).count(), 0)
    assert.deepEqual(errors, [])
  } finally {
    await page.close()
  }
  assert.deepEqual(base.errors(), [])
}
