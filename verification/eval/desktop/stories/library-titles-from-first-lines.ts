import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { openChat, revise, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { cardsShown, searchLibrary, waitForCards } from "../pages/library.ts"
import { card, menuItem } from "../pages/library-folders.ts"
import { frontName, openCard, openLibraryPlace } from "../pages/library-tabs.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-029",
    scenario: "library-titles-from-first-lines",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifacts.list",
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
      "publish both",
      [
        writeFile("outputs/doc_7.md", "\n# Q3 *launch* plan\n\nShip it.\n"),
        publish("outputs/doc_7.md"),
        writeFile("outputs/to-do.md", "Buy *milk*.\n\n# Later\n"),
        publish("outputs/to-do.md"),
      ],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await page.getByRole("tab", { name: "Artifacts" }).click()
    const titled = (name: string, title: string) =>
      waitFor(
        () => card(page, name).locator(".library-card-title").innerText(),
        (shown) => shown === title,
        abort,
        `${name} to be called ${title}`,
      )
    await titled("doc_7.md", "Q3 launch plan")
    await titled("to-do.md", "Buy milk.")

    for (const words of ["LAUNCH", "doc_7"]) {
      await searchLibrary(page, words)
      await waitForCards(page, ["doc_7.md"], abort, `${words} to find the plan`)
    }
    await searchLibrary(page, "")
    await waitFor(
      () => cardsShown(page),
      (names) => names.length === 2,
      abort,
      "both to be listed again",
    )

    const inFront = (title: string) =>
      waitFor(
        () => frontName(page),
        (shown) => shown === title,
        abort,
        `the open tab to be called ${title}`,
      )
    await openCard(page, "doc_7.md")
    await inFront("Q3 launch plan")
    const plan = (await libraryRows(owner)).rows.find((row) => row.name === "doc_7.md")
    assert.ok(plan)
    await revise(owner, chat, plan.artifactId, 1, "# Q4 launch plan\n")
    await inFront("Q4 launch plan")

    await openLibraryPlace(page)
    await titled("doc_7.md", "Q4 launch plan")
    await card(page, "doc_7.md").click({ button: "right" })
    await menuItem(page, "Rename").click()
    const field = page.getByRole("textbox", { name: "Name" })
    const send = page.getByRole("button", { name: "Rename", exact: true })
    assert.equal(await field.inputValue(), "Q4 launch plan")
    assert.equal(await send.isDisabled(), true, "nothing to rename yet")
    await field.fill("doc_7")
    await page.keyboard.press("Enter")
    await titled("doc_7.md", "Doc 7")
    await openCard(page, "doc_7.md")
    await inFront("Doc 7")
    await openLibraryPlace(page)
    await card(page, "doc_7.md").click({ button: "right" })
    await menuItem(page, "Rename").click()
    assert.equal(await field.inputValue(), "doc_7")
    await field.fill("Lisbon")
    await page.keyboard.press("Enter")
    await titled("Lisbon.md", "Lisbon")
    await revise(owner, chat, plan.artifactId, 2, "# Written later\n")
    await waitFor(
      async () => (await libraryRows(owner)).rows.find((row) => row.name === "Lisbon.md"),
      (row) => row?.version === 3,
      abort,
      "the later text to be kept",
    )
    await openCard(page, "Lisbon.md")
    await page
      .locator(".artifact-tab")
      .getByRole("heading", { name: "Written later" })
      .waitFor()
    await inFront("Lisbon")

    await openLibraryPlace(page)
    await titled("Lisbon.md", "Lisbon")
    assert.deepEqual(window.errors(), [])
  },
)
