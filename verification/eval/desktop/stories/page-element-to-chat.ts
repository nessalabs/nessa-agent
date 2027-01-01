import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { projectChatInWindow, shownPage } from "../linked-pages.ts"
import {
  installPointedPages,
  lastPointAsk,
  pageClicks,
  pointedPage,
  pointsKept,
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
      const side = preview.locator("[data-chat-views-side]")
      const chips = side.locator(".desktop-composer-quote")
      const card = preview.getByRole("dialog", { name: "Page element" })
      const mark = page.locator("nessa-point")

      const picksAgain = () =>
        waitFor(
          () => shop.locator("[data-nessa-point]").count(),
          (waiting) => waiting === 0,
          abort,
          `${engine}: the page to let go of the element before`,
        )

      await page.getByRole("link", { name: "the shop" }).click()
      const { key } = await shownPage(page, SHOP, abort)
      const shop = pointedPage(page, key)
      const save = shop.locator("#save")
      await save.click()
      assert.equal(await pageClicks(page), 1, "the page has its clicks before picking")

      await side.waitFor()
      const select = preview.getByRole("button", { name: "Select element" })
      await select.click()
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
      await card.getByRole("button", { name: "Add to message" }).click()
      await card.waitFor({ state: "detached" })
      await chips.getByRole("button", { name: /^Make this the brand blue/ }).waitFor()

      await waitFor(
        () => pointsKept(page),
        (kept) => kept === 1,
        abort,
        `${engine}: the page to be told its first element stays`,
      )
      await shownPage(page, SHOP, abort)
      await picksAgain()
      await shop.getByRole("button", { name: "Undo" }).click({ force: true })
      await comment.waitFor()
      assert.match(
        (await card.locator("blockquote").textContent()) ?? "",
        /Selector: form > button:nth-of-type\(2\)|Selector: button:nth-of-type\(2\)/,
      )
      await card.getByRole("button", { name: "Discard comment" }).click()
      await card.waitFor({ state: "detached" })

      await shownPage(page, SHOP, abort)
      const form = shop.locator("form")
      const { width = 0 } = (await form.boundingBox()) ?? {}
      await picksAgain()
      await form.click({ force: true, position: { x: width - 3, y: 3 } })
      await comment.waitFor()
      const details = card.locator("summary")
      await details.click()
      assert.match(
        (await card.locator("blockquote").textContent()) ?? "",
        /Selector: form\b/,
      )
      await details.click()
      assert.ok(await comment.isVisible(), "closing the details keeps the box")
      await card.getByRole("button", { name: "Discard comment" }).click()
      await card.waitFor({ state: "detached" })
      assert.equal(await chips.count(), 1, "a removed element leaves the message")

      await shownPage(page, SHOP, abort)
      await shop.locator("#orders").hover({ force: true })
      await page.mouse.wheel(0, 80)
      await waitFor(
        () => shop.locator("#orders").evaluate((box) => box.scrollTop),
        (top) => top > 0,
        abort,
        `${engine}: a list on the page to scroll while picking`,
      )

      await chips.getByRole("button", { name: /^Make this the brand blue/ }).click()
      const again = side.getByRole("dialog", { name: "Page element" })
      await again.waitFor()
      await page.keyboard.press("Escape")
      await again.waitFor({ state: "detached" })
      assert.ok(await preview.isVisible(), "Escape in a chip's box keeps the big view")

      const chats = (await owner.sessions.list()).items.map(({ sessionId }) => sessionId)
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["got: ${prompt.text}"] }, { do: "end" }],
      })
      const words = side.getByRole("textbox", { name: "Message" })
      await words.click()
      await page.keyboard.type("Keep the spacing")
      await page.keyboard.press("Enter")
      await chips.waitFor({ state: "detached" })
      await waitFor(
        () => mark.count(),
        (count) => count === 0,
        abort,
        `${engine}: nothing of the picker in the window itself`,
      )

      await preview.getByRole("button", { name: "Stop selecting" }).click()
      await waitFor(
        () => lastPointAsk(page),
        (on) => on === false,
        abort,
        `${engine}: the page to be told picking is over`,
      )
      await shop.locator("nessa-point").waitFor({ state: "detached" })
      await save.click()
      assert.equal(await pageClicks(page), 2, "the page has its clicks back")

      await select.click()
      await shop.locator("nessa-point").waitFor({ state: "attached" })
      await page.keyboard.press("Escape")
      await shop.locator("nessa-point").waitFor({ state: "detached" })
      assert.ok(
        await preview.isVisible(),
        `${engine}: Escape ends picking and keeps the big view`,
      )

      await select.click()
      await shop.locator("nessa-point").waitFor({ state: "attached" })
      await preview.getByRole("button", { name: "Hide chat" }).first().click()
      await select.waitFor({ state: "detached" })
      await shop.locator("nessa-point").waitFor({ state: "detached" })
      await preview.getByRole("button", { name: "Show chat" }).click()
      await select.waitFor()

      const bubble = page
        .locator('[data-chat-views-side] .workspace-message[data-role="user"]')
        .filter({ hasText: "Make this the brand blue" })
      await bubble.locator(".desktop-sent-quotes .desktop-quote-chip").click()
      const sent = preview.locator("[data-quote-card]")
      await sent.waitFor()
      await page.keyboard.press("Escape")
      await sent.waitFor({ state: "detached" })
      assert.ok(await preview.isVisible(), "Escape on a sent element keeps the big view")
      assert.equal(await bubble.getByText("Keep the spacing", { exact: true }).count(), 1)
      await preview.getByRole("button", { name: "Open as a tab" }).click()
      await preview.waitFor({ state: "detached" })
      await shownPage(page, SHOP, abort)
      assert.equal(
        await page.getByRole("button", { name: "Select element" }).count(),
        0,
        "a browser tab offers no picking",
      )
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
        '> HTML: <button id="save" type="button" class="primary"',
        "\nMake this the brand blue\n</page-element>\n\nKeep the spacing",
      ])
        assert.ok(text.includes(part), `${engine}: ${part} in ${text}`)
      assert.equal(text.includes("typed by the person"), false)
      assert.deepEqual(window.errors(), [], `${engine} window errors`)
    }
  },
)
