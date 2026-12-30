import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { projectChatInWindow, shownPage } from "../linked-pages.ts"
import {
  installPointedPages,
  lastPointAsk,
  pageClicks,
  pointedPage,
} from "../pointed-pages.ts"

const SHOP = "http://localhost:4173/settings"

export default story(
  {
    rule: "PAGEPOINT-001",
    scenario: "pick-comment-send",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "world.window.host",
      "agent.mock",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine, { host: "desktop" })
      const { page } = window
      const reply = `It runs at [the shop](${SHOP}).`
      await projectChatInWindow(page, owner, agent, reply, abort)
      await installPointedPages(page)
      const preview = page.locator("[data-link-preview]")
      const composer = page.locator(".project-tab-body .desktop-composer-quote")
      const card = preview.getByRole("dialog", { name: "Page element" })
      const line = preview.locator(".workspace-browser-pick-bar [role=status]")
      const mark = page.locator("nessa-point")

      await page.getByRole("link", { name: "the shop" }).click()
      const { key } = await shownPage(page, SHOP, abort)
      const shop = pointedPage(page, key)
      const save = shop.locator("#save")
      await save.click()
      assert.equal(await pageClicks(page), 1, "the page has its clicks before picking")

      const select = preview.getByRole("button", { name: "Select element" })
      await select.click()
      await line.getByText("Click what you want changed").waitFor()
      await shop.locator("nessa-point").waitFor({ state: "attached" })
      await save.hover({ force: true })
      await save.click({ force: true })
      const comment = card.getByRole("textbox", { name: "Comment" })
      await waitFor(
        () => comment.evaluate((field) => field === field.ownerDocument.activeElement),
        (focused) => focused,
        abort,
        `${engine}: the box beside the element to take the keyboard`,
      )
      assert.equal(await pageClicks(page), 1, "the page never gets the click that picked")
      assert.match(
        (await card.locator("summary").textContent()) ?? "",
        /button “Save changes”/,
      )
      await page.keyboard.type("Make this the brand blue")
      await page.keyboard.press("Enter")
      await card.waitFor({ state: "detached" })
      await line.getByText("1 element on your message").waitFor()

      await shownPage(page, SHOP, abort)
      await shop.locator("h1").click({ force: true })
      await comment.waitFor()
      await card.getByRole("button", { name: "Remove element" }).click()
      await card.waitFor({ state: "detached" })
      await line.getByText("1 element on your message").waitFor()

      await shownPage(page, SHOP, abort)
      await shop.locator("#orders").hover({ force: true })
      await page.mouse.wheel(0, 80)
      await waitFor(
        () => shop.locator("#orders").evaluate((box) => box.scrollTop),
        (top) => top > 0,
        abort,
        `${engine}: a list on the page to scroll while picking`,
      )

      const chats = (await owner.sessions.list()).items.map(({ id }) => id)
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["got: ${prompt.text}"] }, { do: "end" }],
      })
      await preview.getByRole("button", { name: "Send", exact: true }).click()
      await line.getByText("Sent", { exact: true }).waitFor()
      assert.ok(await preview.isVisible(), "the page stays open after Send")

      await page.keyboard.press("Escape")
      await line.waitFor({ state: "detached" })
      assert.equal(await lastPointAsk(page), false, "the page is told picking is over")
      assert.equal(await shop.locator("nessa-point").count(), 0)
      assert.equal(await mark.count(), 0)
      assert.ok(await preview.isVisible(), "Escape ends picking before the pop-up")
      await save.click()
      assert.equal(await pageClicks(page), 2, "the page has its clicks back")
      await page.keyboard.press("Escape")
      await preview.waitFor({ state: "detached" })
      assert.equal(await composer.count(), 0, "Send took the element off the message")

      const bubble = page
        .locator('.project-tab-body .workspace-message[data-role="user"]')
        .filter({ hasText: "Make this the brand blue" })
      await bubble.locator(".desktop-sent-quotes .desktop-quote-chip").waitFor()
      const heard = await waitFor(
        async () => {
          for (const sessionId of chats) {
            const { messages } = await owner.sessions.get({ sessionId })
            const found = messages.find(({ userText }) =>
              userText?.startsWith("<page-element>"),
            )
            if (found?.status === "completed") return found
          }
          return null
        },
        (turn) => turn !== null,
        abort,
        "the agent to answer the picked element",
      )
      assert.ok(heard)
      const text = heard.userText ?? ""
      for (const part of [
        "> button “Save changes”",
        `> Page: ${SHOP}`,
        "> React component: SettingsForm in App (/src/settings-form.tsx:42)",
        "> Selector: #save",
        "background-color: rgb(28, 124, 84)",
        '> HTML: <button id="save" class="primary"',
        "\nMake this the brand blue\n</page-element>",
      ])
        assert.ok(text.includes(part), `${engine}: ${part} in ${text}`)
      assert.equal(text.includes("typed by the person"), false)
      assert.deepEqual(window.errors(), [], `${engine} window errors`)
    }
  },
)
