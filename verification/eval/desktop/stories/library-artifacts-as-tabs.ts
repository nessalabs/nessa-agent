import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { cardsShown, waitForCards } from "../pages/library.ts"
import {
  chatBeside,
  frontName,
  libraryCard,
  openCard,
  openLibraryPlace,
  tabNames,
} from "../pages/library-tabs.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBTAB-001",
    scenario: "library-artifacts-as-tabs",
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
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    for (const name of ["plan.md", "notes.md"])
      await runTurn(
        owner,
        agent,
        chat,
        `publish ${name}`,
        [writeFile(`outputs/${name}`, `# About ${name}\n`), publish(`outputs/${name}`)],
        "published",
        abort,
      )

    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await waitForCards(page, ["notes.md", "plan.md"], abort, "both artifacts listed")

    await openCard(page, "plan.md")
    await page
      .locator(".artifact-tab")
      .getByRole("heading", { name: "About plan.md" })
      .waitFor()
    assert.deepEqual(await tabNames(page), ["Library", "About plan.md"])
    await waitFor(
      () => libraryRows(owner, { sort: "recent" }),
      (read) => read.rows[0]?.name === "plan.md" && read.rows[0].openedAt !== undefined,
      abort,
      "the gateway to hear that the plan was opened",
    )

    await openLibraryPlace(page)
    await libraryCard(page, "plan.md").waitFor()
    await waitFor(
      () => cardsShown(page),
      (names) => names[0] === "plan.md",
      abort,
      "the opened plan to come first when the Library page is back",
    )
    await openCard(page, "plan.md")
    assert.deepEqual(await tabNames(page), ["Library", "About plan.md"], "one tab each")
    assert.equal(await frontName(page), "About plan.md")

    await page.getByRole("button", { name: "Show chat" }).click()
    await chatBeside(page)
      .locator('.workspace-message[data-role="user"] .workspace-bubble')
      .filter({ hasText: "publish plan.md" })
      .waitFor()
    assert.equal(
      await page.locator(".artifact-tab").getByRole("heading").first().isVisible(),
      true,
      "the artifact stays beside its chat",
    )
    await page.getByRole("button", { name: "Hide chat" }).click()
    await chatBeside(page).waitFor({ state: "detached" })

    await page.keyboard.press("ControlOrMeta+w")
    await libraryCard(page, "plan.md").waitFor()

    await openCard(page, "notes.md")
    await page.getByRole("button", { name: "Show chat" }).waitFor()
    await owner.calls.sessions.archive({ conversationId: chat })
    const unlisted = page.getByRole("button", { name: "This chat isn't in your list" })
    await unlisted.waitFor()
    assert.equal(await unlisted.isDisabled(), true, "an archived chat is not deleted")
    await owner.calls.sessions.unarchive({ conversationId: chat })
    await page.getByRole("button", { name: "Show chat" }).waitFor()
    await owner.calls.sessions.delete({ conversationId: chat })
    const missing = page.getByRole("button", { name: "Show chat" })
    await waitFor(
      () => missing.isEnabled(),
      (enabled) => enabled,
      abort,
      "a new chat to be offered for the one that was deleted",
    )
    assert.equal(
      await page
        .locator(".artifact-tab")
        .getByRole("heading", { name: "About notes.md" })
        .isVisible(),
      true,
      "the artifact outlives its chat",
    )
    assert.deepEqual(await tabNames(page), ["Library", "About notes.md"])
    assert.deepEqual(window.errors(), [])
  },
)
