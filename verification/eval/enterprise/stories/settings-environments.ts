import assert from "node:assert/strict"
import { join } from "node:path"
import type { Page } from "playwright"
import { gateway, mock, openSettings, person, story, waitFor } from "../../src/index.ts"
import type { PersonClient } from "../../src/api.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { startHostedOrgGateway, writeNativeConfig } from "../guest-topology.ts"
import {
  completeAddOrganizationSignIn,
  signInHostedSession,
  type HostedSession,
} from "../hosted-window.ts"

const ORGANIZATION = "Acme Robotics"
const ADMIN_EMAIL = "first.admin.environments@eval.example"
const ADMIN = "user_environments_admin"
const UI_MS = 30_000
const PICKER = "[data-settings-environment]"
const ROW = '[data-setting="auto-pick"]'
const CHOICE = `${ROW} [data-auto-pick-choice]`

type EasyChoices = "you" | "wait"
const LABEL = { you: "Wait for me", wait: "Pick after a wait" } as const

const easyChoices = async (client: PersonClient) =>
  (await client.conversation.decisionHelperSettings()).defaults.easyChoices

async function choose(page: Page, trigger: string, label: string) {
  await page.locator(trigger).click({ timeout: UI_MS })
  await page
    .getByRole("menuitemradio", { name: label, exact: true })
    .click({ timeout: UI_MS })
}

async function linedUp(page: Page) {
  return page.evaluate(
    ({ picker }) => {
      const box = (selector: string) => {
        const element = document.querySelector(selector)
        if (!element) throw new Error(`No ${selector}`)
        return element.getBoundingClientRect()
      }
      const middle = (rect: DOMRect) => rect.top + rect.height / 2
      return {
        right: Math.abs(
          box(`${picker} svg`).right - 3 - box('[data-slot="settings-group"]').right,
        ),
        middle: Math.abs(middle(box(picker)) - middle(box("#settings-heading"))),
      }
    },
    { picker: PICKER },
  )
}

export default story(
  {
    rule: "SETENV-006",
    scenario: "picker-lines-up",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, seed, abort }) => {
    assert.ok(world.gateway, "world has a local gateway")
    writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
    await world.server.restart()
    const step = () => AbortSignal.any([abort, AbortSignal.timeout(UI_MS)])
    const org = await startHostedOrgGateway(
      {
        executable: gatewayExecutable(undefined, process.env, repoRoot),
        instance: `eval-environments-${seed}`,
        configPath: join(world.gateway.namespace, "config.json"),
        oidc: { provider: "oidc", organization: false, groupsClaim: "role" },
        environment: {
          NESSA_ORGANIZATION_NAME: ORGANIZATION,
          NESSA_IDENTITY_MEMBERS: "roster",
          NESSA_IDENTITY_FIRST_ADMIN: ADMIN_EMAIL,
        },
      },
      abort,
    )
    let session: HostedSession | undefined
    let closed = false
    try {
      org.idp.person(ADMIN, { email: ADMIN_EMAIL, name: "Environments Admin" })
      session = await signInHostedSession(
        org.url,
        ADMIN,
        () => world.clock.wallNow(),
        `eval-environments-${seed}`,
      )
      const acme = session.client
      const local = await people.owner.app()
      const { page, errors } = await people.owner.window("chromium", {
        host: "desktop",
        firstLaunch: true,
      })
      const cover = page.locator('[data-cover="workspace-first-launch"]')
      await cover
        .locator('[data-first-launch-choice="organization"]')
        .click({ timeout: UI_MS })
      await completeAddOrganizationSignIn(page, org.url, org.idp, ADMIN, abort)
      await cover.waitFor({ state: "detached", timeout: UI_MS })

      const switcher = page.locator("[data-workspace-switcher]")
      await waitFor(
        async () => (await switcher.getAttribute("data-active-workspace")) ?? "local",
        (active) => active !== "local",
        step(),
        "the joined organization to be the window's workspace",
      )
      const acmeName = (
        (await switcher.locator(".gateway-switcher-label").textContent()) ?? ""
      ).trim()
      assert.ok(acmeName, "the organization has a name in the window")

      for (const client of [local, acme]) {
        const { rev } = await client.conversation.decisionHelperSettings()
        await client.conversation.setDecisionHelper({
          change: { kind: "setEasyChoices", easyChoices: "wait", easyAfterSeconds: 300 },
          baseRev: rev,
        })
      }
      const both = async () => [await easyChoices(local), await easyChoices(acme)]
      const settled = (wanted: readonly EasyChoices[], what: string) =>
        waitFor(both, (kept) => String(kept) === String(wanted), step(), what)

      await openSettings(page, step(), "Chat")
      const picker = page.locator(PICKER)
      await picker.filter({ hasText: "All environments" }).waitFor({ timeout: UI_MS })
      await page
        .locator(CHOICE)
        .filter({ hasText: LABEL.wait })
        .waitFor({ timeout: UI_MS })
      for (const width of [1440, 1000, 760, 600]) {
        await page.setViewportSize({ width, height: 800 })
        const off = await waitFor(
          () => linedUp(page),
          (each) => each.right <= 1 && each.middle <= 1,
          step(),
          `the picker to line up with the cards and the title at ${width}`,
        )
        assert.ok(off.right <= 1 && off.middle <= 1)
      }
      await page.setViewportSize({ width: 1440, height: 900 })

      await choose(page, CHOICE, LABEL.you)
      await settled(["you", "you"], "one change to reach both environments")

      await choose(page, PICKER, acmeName)
      await choose(page, CHOICE, LABEL.wait)
      await settled(["you", "wait"], "a change on the organization only")
      await page
        .locator(ROW)
        .getByText(`Only on ${acmeName}.`)
        .waitFor({ timeout: UI_MS })

      await choose(page, PICKER, "All environments")
      await page.locator(ROW).getByText(`Different on ${acmeName}.`).waitFor({
        timeout: UI_MS,
      })
      assert.equal((await page.locator(CHOICE).innerText()).trim(), "Mixed")

      session.client.close()
      session = undefined
      closed = true
      await org.close()
      await page
        .locator(CHOICE)
        .filter({ hasText: LABEL.you })
        .waitFor({ timeout: UI_MS })
      await choose(page, CHOICE, LABEL.wait)
      await waitFor(
        () => easyChoices(local),
        (kept) => kept === "wait",
        step(),
        "the change to reach This Mac while the organization is offline",
      )
      await page
        .locator(ROW)
        .getByText(`${acmeName} missed this change.`)
        .waitFor({ timeout: UI_MS })

      await page.keyboard.press("ControlOrMeta+KeyB")
      await page
        .getByRole("button", { name: "Close Settings", exact: true })
        .click({ timeout: UI_MS })
      await page.locator(".settings").waitFor({ state: "detached", timeout: UI_MS })
      const stopped = `ws://${new URL(org.url).host}/`
      assert.deepEqual(
        errors().filter((each) => !each.includes(stopped)),
        [],
      )
    } finally {
      session?.client.close()
      if (!closed) await org.close()
    }
  },
)
