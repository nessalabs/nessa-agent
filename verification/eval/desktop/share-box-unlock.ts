import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import { openArtifactInWindow, openChat, runTurn } from "./artifacts.ts"
import { startPagesCloud } from "./pages-cloud.ts"
import { pressInBox, shareBox, signInToPages, VAULT_PASSWORD } from "./pages/share-box.ts"
import { UNLOCK_DIALOG } from "./pages/vault.ts"
import { publish, writeFile } from "./steps/artifacts.ts"

const TRIP = "<!doctype html><title>Trip</title><p>Day one</p>\n"

export async function unlockFromTheBox(
  engine: "chromium" | "webkit",
  { world, people, abort }: CheckContext,
) {
  const cloud = await startPagesCloud(() => world.clock.wallNow())
  try {
    await world.server.restart({
      env: { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) },
    })
    const client = await people.owner.client()
    await signInToPages(client, abort)
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "make the trip page",
      [writeFile("trip.html", TRIP), publish("trip.html")],
      "published",
      abort,
    )
    await client.calls.account.lockVault()
    const { page, errors } = await people.owner.window(engine)
    page.setDefaultTimeout(20_000)
    await openArtifactInWindow(page, chat, "trip.html", abort)
    await page.locator('[data-artifact-view] [data-artifact-action="publish"]').click()
    const locked = shareBox(page).getByText("Unlock your Nessa vault first.")
    const dialog = page.locator(UNLOCK_DIALOG)
    const closed = () =>
      waitFor(
        () => dialog.count(),
        (count) => count === 0,
        abort,
        "the unlock dialog to close",
      )
    await locked.waitFor()
    await pressInBox(page, "Unlock")
    await dialog.getByRole("button", { name: "Later", exact: true }).click()
    await closed()
    assert.equal(await locked.count(), 1, "the Share box stays and still says why")

    await pressInBox(page, "Unlock")
    await dialog.getByLabel("Password", { exact: true }).fill(VAULT_PASSWORD)
    await dialog.getByRole("button", { name: "Unlock", exact: true }).click()
    await closed()
    await shareBox(page).getByRole("textbox", { name: "Address" }).waitFor()
    assert.deepEqual(cloud.pages(), [], "unlocking publishes nothing")

    await pressInBox(page, "Publish")
    await shareBox(page).getByText("Version 1 is live.", { exact: true }).waitFor()
    assert.equal(cloud.pages().length, 1)
    assert.deepEqual(errors(), [])
  } finally {
    await cloud.close()
  }
}
