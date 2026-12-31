import assert from "node:assert/strict"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import type { Locator, Page } from "playwright"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"
import { editArtifact, end, publish, say, writeFile } from "../steps/artifacts.ts"

const pageThatActs = (outside: string) => `<!doctype html>
<h1>Tap counter</h1>
<button id="count">0</button>
<button id="leave">Leave</button>
<button id="grab">Grab</button>
<a id="link" href="${outside}/link">Away</a>
<input id="field" aria-label="Page field">
<p id="tried"></p>
<img src="${outside}/image">
<script>
const said = (name) => (tried.textContent += name + " ")
count.onclick = () => (count.textContent = Number(count.textContent) + 1)
leave.onclick = () => {
  try { open("${outside}/window") ? said("opened") : said("kept") } catch { said("kept") }
  try { top.location.href = "${outside}/top"; said("moved") } catch { said("stayed") }
}
fetch("${outside}/fetch").then(() => said("fetched"), () => said("offline"))
const asks = {
  "ui/open-link": { url: "${outside}/asked" },
  "ui/message": { role: "user", content: [{ type: "text", text: "from the page" }] },
  "tools/call": { name: "publish_file", arguments: { path: "outputs/counter.html" } },
  "ui/save-file": { filename: "a.txt", mime: "text/plain", content: "from the page" },
}
for (const [method, params] of Object.entries(asks))
  parent.postMessage({ jsonrpc: "2.0", id: method, method, params }, "*")
grab.onclick = () => setTimeout(() =>
  setInterval(() => { field.focus(); window.focus() }, 50), 500)
</script>`

const isDarkInk = (color: string) => {
  const [lightness = 0] = (color.match(/[\d.]+/g) ?? []).map(Number)
  return color.startsWith("rgb") ? lightness < 128 : lightness < 0.5
}

const showPage = (artifactId: string) => ({
  do: "tool" as const,
  title: "Show a view",
  call: {
    server: "nessa-agents",
    tool: "show_view",
    arguments: {
      kind: "page",
      page: { artifactId, title: "Tap counter", height: "medium" },
      actions: [{ id: "done", label: "Done", answer: "I am done counting." }],
      fallback: "A counter to tap.",
    },
  },
})

export default story(
  {
    rule: "CHATVIEW-021",
    scenario: "page-shows-and-cannot-act",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed page chat",
      abort,
    )
    const title = "Page chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const window = hostWindow.page
    await openChat(window, conversationId)
    const { panel, errors } = await openPanel(window, world.gateway, title)

    const reached: string[] = []
    const outside = createServer((request, response) => {
      reached.push(request.url ?? "")
      response.writeHead(200, { "access-control-allow-origin": "*" }).end("reached")
    })
    await new Promise<void>((resolve) => outside.listen(0, "127.0.0.1", resolve))
    const address = `http://127.0.0.1:${(outside.address() as AddressInfo).port}`
    const saves: string[] = []
    for (const page of [panel, window])
      page.on("download", (file) => saves.push(file.suggestedFilename()))

    const view = () => client.sessions.get({ sessionId: conversationId })
    const turnsNow = async () =>
      new Set((await view()).messages.map((each) => each.turnId))
    const ask = async (text: string, steps: readonly unknown[]) => {
      await kiro.queueTurn({ steps: [...steps, end] } as Parameters<
        typeof kiro.queueTurn
      >[0])
      const known = await turnsNow()
      await sendText(client, conversationId, text)
      return waitForTurn(
        client,
        conversationId,
        known,
        text,
        abort,
        `the turn for “${text}”`,
      )
    }
    const card = (page: Page) =>
      page.locator("[data-view]").filter({ hasText: "Tap counter" })
    const typedIn = async (field: Locator) =>
      (await field.textContent()) || (await field.inputValue())
    const inside = (page: Page) =>
      card(page).locator("iframe").contentFrame().locator("iframe").contentFrame()
    const reads = (page: Page, selector: string, wanted: RegExp) =>
      waitFor(
        () => inside(page).locator(selector).textContent({ timeout: STEP_MS }),
        (text) => wanted.test(text ?? ""),
        abort,
        `${selector} in ${page === panel ? "the panel" : "the main window"} to read ${wanted}`,
      )

    try {
      const made = await ask("make me a counter", [
        writeFile("outputs/counter.html", pageThatActs(address)),
        publish("outputs/counter.html"),
        say("Made it."),
      ])
      const artifactId = (await view()).artifacts[0]?.artifactId
      assert.ok(artifactId, JSON.stringify(made.turn))
      const shown = await ask("show it", [showPage(artifactId), say("There it is.")])
      const [shownView] = shown.turn.views ?? []
      assert.equal(shownView?.page?.file?.version, 1, JSON.stringify(shown.turn))

      const known = await turnsNow()
      const pagesOpen = window.context().pages().length
      for (const page of [panel, window]) {
        await card(page).getByText("Made by the agent").waitFor({ timeout: STEP_MS })
        await reads(page, "#tried", /offline/)
        const ink = () =>
          inside(page)
            .locator("body")
            .evaluate((body) => getComputedStyle(body).color)
        await page.evaluate(() => {
          const key = "nessa.desktop.color-scheme"
          localStorage.setItem(key, "system")
          dispatchEvent(
            new StorageEvent("storage", {
              key,
              newValue: "system",
              storageArea: localStorage,
            }),
          )
        })
        for (const colorScheme of ["light", "dark"] as const) {
          await page.emulateMedia({ colorScheme })
          await waitFor(
            ink,
            (color) => isDarkInk(color) === (colorScheme === "light"),
            abort,
            `the page to be drawn for a ${colorScheme} screen`,
          )
        }
        const composer = page.getByRole("textbox", { name: "Message" }).last()
        const at = page.url()
        await inside(page).locator("#count").click({ timeout: STEP_MS })
        await reads(page, "#count", /^1$/)
        await inside(page).locator("#leave").click({ timeout: STEP_MS })
        await reads(page, "#tried", /kept stayed/)
        await inside(page).locator("#link").click({ timeout: STEP_MS })
        await reads(page, "#count", /^1$/)
        assert.equal(page.url(), at)
        await inside(page).locator("#grab").click({ timeout: STEP_MS })
        await composer.click({ timeout: STEP_MS })
        await card(page)
          .getByText("Closed because it kept taking the keyboard")
          .waitFor({ timeout: STEP_MS })
        await page.keyboard.type("still mine", { delay: 20 })
        assert.match(await typedIn(composer), /still mine/)
        await card(page).getByRole("button", { name: "Open" }).click({ timeout: STEP_MS })
        await reads(page, "#count", /^0$/)
      }
      assert.equal(window.context().pages().length, pagesOpen)
      assert.deepEqual(reached, [], "the page reached a server")
      assert.deepEqual(saves, [], "the page saved a file")
      assert.deepEqual(await turnsNow(), known, "the page sent nothing to the chat")

      await ask("change the file", [
        editArtifact(artifactId, [
          { old: "<h1>Tap counter</h1>", new: "<h1>Other</h1>" },
        ]),
        say("Changed the file."),
      ])
      await reads(window, "h1", /^Tap counter$/)

      await kiro.queueTurn({
        steps: [{ do: "text", chunks: ["Heard: ${prompt.text}"] }, { do: "end" }],
      })
      const beforeDone = await turnsNow()
      await card(panel).getByRole("button", { name: "Done" }).click({ timeout: STEP_MS })
      const done = await waitForTurn(
        client,
        conversationId,
        beforeDone,
        "I am done counting.",
        abort,
        "the turn for Done",
      )
      assert.equal(done.turn.press?.action, "done")
      assert.match(replyText(done.turn), /I am done counting\./)
      assert.deepEqual(errors, [])
    } finally {
      outside.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)
