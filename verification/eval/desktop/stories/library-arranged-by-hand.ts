import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import {
  card,
  menuItem,
  nameField,
  tile,
  waitForFocus,
} from "../pages/library-folders.ts"
import { openLibraryPlace, tabNames } from "../pages/library-tabs.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBACT-012",
    scenario: "arranged-on-a-gateway",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifact.library",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish a plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await page.getByRole("tab", { name: "Artifacts" }).click()
    await card(page, "plan.md").waitFor()

    await page.locator(".library-title").click({ button: "right" })
    await menuItem(page, "New folder").click()
    await nameField(page).fill("Trips/Lisbon")
    await page.keyboard.press("Enter")
    await page.getByText("Couldn’t use that name").waitFor()
    await page.getByText("A name can’t have a slash in it.").waitFor()
    await nameField(page).fill("Trips")
    await page.keyboard.press("Enter")
    await tile(page, "Trips").waitFor()

    const refused = page.getByText("Couldn’t use that name")
    await tile(page, "Trips").focus()
    await page.keyboard.press("F2")
    await nameField(page).fill("a/b")
    await page.keyboard.press("Enter")
    await refused.waitFor()
    await page.keyboard.press("Escape")
    await nameField(page).waitFor({ state: "detached" })
    await refused.waitFor({ state: "detached", timeout: 2_000 })
    await tile(page, "Trips").focus()
    await page.keyboard.press("F2")
    await nameField(page).fill("a/b")
    await page.locator(".library-title").click()
    await nameField(page).waitFor({ state: "detached" })
    await refused.waitFor()
    await tile(page, "Trips").waitFor()
    await tile(page, "Trips").focus()
    await page.keyboard.press("F2")
    await nameField(page).fill("a/b")
    await page.keyboard.press("Enter")
    await nameField(page).and(page.locator(":focus")).waitFor()
    await page.locator(".library-title").click()
    await nameField(page).waitFor({ state: "detached" })
    await tile(page, "Trips").waitFor()

    await card(page, "plan.md").click({ button: "right" })
    await menuItem(page, "Move to Trips").click()
    await card(page, "plan.md").waitFor({ state: "detached" })
    await tile(page, "Trips").click()
    await card(page, "plan.md").click({ button: "right" })
    await menuItem(page, "Rename").click()
    const name = page.getByRole("textbox", { name: "Name" })
    assert.equal(await name.inputValue(), "Plan", "it starts from the title")
    await name.fill("Lisbon")
    await page.keyboard.press("Enter")
    await card(page, "Lisbon.md").waitFor()
    await waitForFocus(page, "More for Lisbon", abort, "focus to return to the card")

    const { folders } = await owner.calls.artifacts.listFolders()
    assert.deepEqual(
      folders.map((folder) => folder.name),
      ["Trips"],
    )
    const [trips] = folders
    assert.ok(trips)

    await page.locator(".library-title").click({ button: "right" })
    await menuItem(page, "New artifact").click()
    await waitFor(
      () => tabNames(page),
      (names) => names.includes("Untitled"),
      abort,
      "the new artifact to open",
    )
    const { rows } = await libraryRows(owner, { folderId: trips.folderId })
    assert.deepEqual(rows.map((row) => row.name).sort(), ["Lisbon.md", "Untitled.md"])
    assert.equal(
      rows.find((row) => row.name === "Untitled.md")?.conversationId,
      undefined,
      "it is in no chat",
    )

    await openLibraryPlace(page)
    await card(page, "Untitled.md").waitFor()
    await page.locator(".library-crumb-back").first().click()
    await tile(page, "Trips").focus()
    await page.keyboard.press("Delete")
    await tile(page, "Trips").waitFor({ state: "detached" })
    await card(page, "Lisbon.md").waitFor()
    await card(page, "Untitled.md").waitFor()
    assert.deepEqual(window.errors(), [])
  },
)
