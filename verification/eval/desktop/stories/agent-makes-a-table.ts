import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"
import { namespaceOf } from "../namespace.ts"

const MAKE = [
  "create table orders (id integer primary key, status text, total_cents integer)",
  "insert into orders values (1, 'paid', 700), (2, 'pending', 2070), (3, 'paid', 3440)",
].join("; ")
const make = `const { DatabaseSync } = require("node:sqlite"); new DatabaseSync("shop.db").exec(${JSON.stringify(MAKE)})`

const read = (tool: string, args: object) => ({
  do: "tool",
  title: tool,
  call: { server: "nessa-databases", tool, arguments: args },
})

export default story(
  {
    rule: "DATABASE-010",
    scenario: "made-seen-filtered-refused",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { page, errors } = await people.owner.window("chromium")
    await page.setViewportSize({ width: 1280, height: 860 })
    await advancedMode(page, abort)
    await projectChatInWindow(page, owner, codex, "In the app.", abort)
    const { items } = await owner.sessions.list({})
    assert.equal(items.length, 1, "the one chat")
    const sessionId = items[0]!.sessionId
    const beside = page.locator('[data-companion="/database"]').first()
    assert.equal(await beside.count(), 0, "no database yet")

    const nessa = namespaceOf(world.server.directory)
    const steps = [
      { do: "write", path: "make.cjs", text: make },
      {
        do: "run",
        title: "Make the orders",
        script: `'${process.execPath}' make.cjs`,
        save: "made",
      },
      {
        do: "run",
        title: "Keep a copy of Nessa's data",
        script: `mkdir kept && cp -R '${nessa}/auth' '${nessa}/conversations' kept/ && test -f kept/auth/secrets.sqlite3 && echo kept-$((20 + 22))`,
        save: "kept",
      },
      read("read_rows", { database: "shop.db", table: "orders" }),
      read("read_rows", { sql: "select sum(total_cents) * 3 as thrice from orders" }),
    ]
    await runTurn(owner, codex, sessionId, "Make it.", steps, "Made.", abort)
    const told = JSON.stringify(await owner.sessions.get({ sessionId }))
    assert.ok(!make.includes("18630"))
    assert.match(told, /18630/, "the agent read what it made")
    assert.match(told, /kept-42/, "a copy of Nessa's data is in the project")

    const found = await owner.databases.list({ sessionId })
    assert.deepEqual(
      found.items.map(({ source }) => source),
      ["shop.db"],
      "the gateway finds what the agent made, and not Nessa's own data",
    )
    await waitFor(
      () =>
        page
          .locator("[data-companion], [data-companions]")
          .evaluateAll((all) => all.map((one) => one.ariaLabel)),
      (labels) => labels.includes("Open Database"),
      abort,
      "the button that opens the database beside the chat",
    )
    await beside.click()
    const big = page.locator('[data-companion-view="database"]')
    const rows = big.locator("tbody tr")
    await big.getByText("3 rows", { exact: true }).waitFor()
    assert.equal(await rows.count(), 3)

    await big.getByRole("button", { name: "Filter", exact: true }).click()
    const form = big.getByRole("form", { name: "New filter" })
    await form.getByRole("button", { name: /^Column:/ }).click()
    await page.getByRole("menuitemradio", { name: "status", exact: true }).click()
    await form.getByLabel("Value", { exact: true }).fill("paid")
    await page.keyboard.press("Enter")
    await big.getByText("2 rows", { exact: true }).waitFor()
    await big.getByRole("button", { name: "Remove status contains paid" }).click()
    await big.getByText("3 rows", { exact: true }).waitFor()

    await big.getByRole("button", { name: "SQL", exact: true }).click()
    const sql = big.getByRole("textbox", { name: "SQL", exact: true })
    await sql.fill("delete from orders")
    await page.keyboard.press("ControlOrMeta+Enter")
    const why = "Only a query that reads can run here."
    await big.getByRole("alert").getByText(why, { exact: true }).waitFor()
    assert.equal(await sql.inputValue(), "delete from orders")
    await sql.fill("select count(*) as left_over from orders")
    await page.keyboard.press("ControlOrMeta+Enter")
    await big.getByRole("columnheader", { name: "left_over" }).waitFor()
    assert.equal((await rows.first().innerText()).trim(), "3", "nothing was deleted")
    assert.deepEqual(errors(), [])
  },
)
