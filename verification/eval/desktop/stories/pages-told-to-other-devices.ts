import assert from "node:assert/strict"
import { defaultModel } from "../linked-folder-chats.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { commandKey } from "../../src/command-key.ts"
import { goTo, openWindow } from "../browser-bookmark.ts"

export default story(
  {
    rule: "BROWSERPAGES-005",
    scenario: "listed-elsewhere-while-the-window-is-open",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async (context) => {
    const { people, world, abort } = context
    let phone = await people.owner.app()
    const { project } = await phone.projects.create({
      name: "Shop",
      agent: "claude",
      model: await defaultModel(phone),
      coordinator: false,
    })
    const { page, errors } = await openWindow("chromium", context)
    await page.evaluate(() => {
      const win = window as unknown as Record<string, unknown>
      win.__fakeBrowserEveryday = ({ kind }: { kind: string }) =>
        Promise.resolve(
          kind === "historyList" ? { kind: "visits", more: false, rows: [] } : null,
        )
    })
    const listed = (want: readonly string[], what: string) =>
      waitFor(
        async () => {
          const { projectId } = project
          const { items } = await phone.window.listBrowserPages({ projectId })
          return items.map(
            ({ address, open }) => `${open ? "open" : "visited"} ${address}`,
          )
        },
        (now) => now.join() === want.join(),
        AbortSignal.any([abort, AbortSignal.timeout(20_000)]),
        what,
      )

    await page.locator(".issues-side").getByText("Shop", { exact: true }).first().click()
    const open = async (address: string) => {
      await page.keyboard.press(`${await commandKey(page)}+t`)
      await goTo(page, address)
    }
    await open("one.test/start")
    await listed(["open https://one.test/start"], "the first page")
    await open("two.test/start")
    const both = ["open https://two.test/start", "open https://one.test/start"]
    await listed(both, "both pages of the project's tabs")

    await world.server.restart()
    phone = await people.owner.app()
    await listed(both, "the window to tell a new gateway again")

    await page.close()
    await listed([], "nothing once the window is gone")
    assert.deepEqual(
      errors().filter((error) => !/ERR_CONNECTION_(REFUSED|RESET)/.test(error)),
      [],
    )
  },
)
