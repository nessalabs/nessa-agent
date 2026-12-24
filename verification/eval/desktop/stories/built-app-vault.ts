import assert from "node:assert/strict"
import type { PersonClient } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  builtApp,
  NESSA,
  VAULT_SETUP as SETUP,
  WORK_HERE,
} from "../native-app/built-app.ts"
import { UNLOCK_DIALOG as UNLOCK } from "../pages/vault.ts"
import { CONTROL, type NativePage } from "../native-app/webdriver.ts"

const FIRST = "cobalt orchard lantern for the built app"
const SECOND = "amber harbour compass for the built app"
const CHANGE = "[data-vault-change]"
const shown = `return document.querySelectorAll(arguments[0]).length`

export default story(
  {
    rule: "BUILTAPP-003",
    scenario: "vault-lives-and-dies-with-the-built-app",
    needs: ["world.local", "world.window.native", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const app = await builtApp(world, abort)
    let kept: readonly string[]
    try {
      const window = await app.drive(NESSA)
      await setUp(window, client)
      await window.read(`window.beforeReload = true; location.reload()`)
      await window.until<boolean>(
        `return window.beforeReload === undefined`,
        (fresh) => fresh,
        "the reload to replace the page",
      )
      await mounted(window)
      assert.equal(await state(client), "unlocked", "a reload locked the vault")
      assert.equal(await window.read<number>(shown, UNLOCK), 0)
      await window.close()
      await becomes(client, "locked", abort, "closing the app to lock the vault")

      const again = await app.drive(NESSA)
      await mounted(again)
      await refuses(again, client, "a phrase nobody ever set")
      await unlock(again, FIRST)
      await becomes(client, "unlocked", abort, "the right phrase to unlock the vault")

      await change(again)
      assert.equal(await state(client), "locked", "a new passphrase seals the vault")
      await again.click(`${CHANGE} button`, "Unlock vault")
      await refuses(again, client, FIRST)
      await unlock(again, SECOND)
      await becomes(client, "unlocked", abort, "the new phrase to unlock the vault")
    } catch (error) {
      throw new Error(`${String(error)}\n${app.output().slice(-4_000)}`, { cause: error })
    } finally {
      kept = await app.stop()
      client.close()
    }
    assert.deepEqual(kept, [], "the built app left a process behind")
  },
)

const state = async (client: PersonClient) =>
  (await client.calls.account.getVaultStatus()).state

const becomes = (
  client: PersonClient,
  wanted: string,
  abort: AbortSignal,
  what: string,
) =>
  waitFor(
    () => state(client),
    (now) => now === wanted,
    abort,
    what,
  )

const gone = (window: NativePage, selector: string) =>
  window.until<number>(shown, (count) => count === 0, `${selector} to close`, selector)

const mounted = (window: NativePage) =>
  window.until<number>(
    shown,
    (count) => count === 1,
    "the desktop workspace to mount",
    "[data-workspace]",
  )

async function setUp(window: NativePage, client: PersonClient): Promise<void> {
  await mounted(window)
  const [phrase, again] = [
    `${SETUP} input[id$="-password"]`,
    `${SETUP} input[id$="-again"]`,
  ]
  await window.fill(phrase, "qwertyuiopasdfghjkl")
  await window.fill(again, "qwertyuiopasdfghjkl")
  await window.click(`${SETUP} button`, "Create vault")
  await window.until<string>(
    `return document.querySelector(arguments[0])?.textContent ?? ""`,
    (text) => text.includes("easy to guess"),
    "a common passphrase to be refused",
    `${SETUP} [role="alert"]`,
  )
  assert.equal(await state(client), "unconfigured")
  await window.fill(phrase, FIRST)
  await window.fill(again, FIRST)
  await window.click(`${SETUP} button`, "Create vault")
  await gone(window, SETUP)
  await window.click(WORK_HERE)
  assert.equal(await state(client), "unlocked")
}

async function unlock(window: NativePage, phrase: string): Promise<void> {
  await window.fill(`${UNLOCK} input[type="password"]`, phrase)
  await window.click(`${UNLOCK} button`, "Unlock")
  await gone(window, UNLOCK)
}

async function refuses(
  window: NativePage,
  client: PersonClient,
  phrase: string,
): Promise<void> {
  const input = `${UNLOCK} input[type="password"]`
  await window.fill(input, phrase)
  await window.click(`${UNLOCK} button`, "Unlock")
  await window.until<string>(
    `return document.querySelector(arguments[0])?.textContent ?? ""`,
    (text) => text.includes("didn’t unlock"),
    "the wrong passphrase to be refused",
    `${UNLOCK} [role="alert"]`,
  )
  assert.equal(
    await window.read<string>(`return document.querySelector(arguments[0]).value`, input),
    "",
    "a refused passphrase stays in the field",
  )
  assert.equal(await state(client), "locked")
}

async function change(window: NativePage): Promise<void> {
  if ((await window.read<number>(shown, ".settings")) === 0)
    await window.press(CONTROL, ",")
  await window.click(".settings-nav-item", "Security")
  await window.click("button", "Change password")
  await window.fill(`${CHANGE} input[id$="-password"]`, SECOND)
  await window.fill(`${CHANGE} input[id$="-again"]`, SECOND)
  await window.click(`${CHANGE} button[type="submit"]`)
  await window.until<string | null>(
    `return document.querySelector(arguments[0])?.getAttribute("data-vault-change") ?? null`,
    (kind) => kind === "finished",
    "the passphrase change to finish",
    CHANGE,
  )
}
