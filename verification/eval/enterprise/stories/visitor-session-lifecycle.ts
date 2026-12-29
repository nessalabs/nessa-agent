import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { chromium, type Browser, type Page } from "playwright"
import {
  advancedMode,
  closeSettings,
  enterprise,
  enterpriseOf,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { settled } from "../../desktop/conversations.ts"
import { signInHostedSession } from "../hosted-window.ts"
import { linkOrganizations } from "../linked-organizations.ts"
import { startPublicOriginFront, type PublicOriginFront } from "../public-origin-front.ts"
import {
  changeShareFromWindow,
  openSharedChat,
  shareFromWindow,
} from "../share-window.ts"

const PAST_ROSTER_WARM_UP_MS = 335_000
const UI_TIMEOUT_MS = 60_000

let fronts: readonly PublicOriginFront[] = []

async function windowAt(
  browser: Browser,
  front: PublicOriginFront,
  errors: string[],
  abort: AbortSignal,
): Promise<Page> {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    proxy: { server: front.proxy, bypass: "127.0.0.1,localhost" },
    ignoreHTTPSErrors: true,
  })
  const page = await context.newPage()
  page.on("pageerror", (error) => errors.push(error.message))
  await page.goto(`${front.origin}/`, {
    waitUntil: "domcontentloaded",
    timeout: UI_TIMEOUT_MS,
  })
  await page.locator("[data-composer-field]").first().waitFor({ timeout: UI_TIMEOUT_MS })
  await advancedMode(page, abort)
  await closeSettings(page, abort)
  return page
}

export default story(
  {
    rule: "VISIT-006",
    scenario: "visitor-opens-shared-chat",
    needs: [
      "world.local",
      "world.window.chromium",
      "enterprise.authority",
      "enterprise.link",
      "agent.mock",
      "clock.warp.wall",
      "clock.warp.monotonic",
    ],
    world: {
      gateway: enterprise({
        linked: true,
        joined: false,
        secondOrg: true,
        fronts: async () => {
          fronts = [
            await startPublicOriginFront("acme.test"),
            await startPublicOriginFront("globex.test"),
          ]
          return fronts
        },
      }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, agents, abort }) => {
    const harness = enterpriseOf(world)
    const [acmeFront, globexFront] = fronts
    assert.ok(acmeFront && globexFront, "both organizations are served at an address")
    const browser = await chromium.launch()
    const errors: string[] = []
    try {
      const [acme, globex] = await linkOrganizations(
        world,
        [acmeFront.plain, globexFront.plain],
        abort,
      )
      const sessionId = randomUUID()
      await newChat(acme.admin, { sessionId, agent: agents.codex.kind })
      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: ["hello from Acme"] }, { do: "end" }],
      })
      await sendText(acme.admin, sessionId, "opening")
      assert.equal(await settled(acme.admin, sessionId, "opening", abort), "completed")
      await world.clock.warp("monotonic", PAST_ROSTER_WARM_UP_MS)
      await world.clock.warp("wall", PAST_ROSTER_WARM_UP_MS)

      harness.idp.signInAs("admin_b")
      const visitors = await windowAt(browser, globexFront, errors, abort)

      const { client: owner } = await signInHostedSession(
        acmeFront.plain,
        "admin_a",
        () => world.clock.wallNow(),
        "eval-owner",
      )
      const { elsewhere } = await waitFor(
        () => owner.sharing.getShareCandidates(),
        (read) => read.elsewhere?.[0]?.people[0]?.name === "Gil Globex",
        AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
        "Acme to be offered the person of Globex by name",
      )
      const [found] = elsewhere ?? []
      assert.equal(found?.organization.organization, globex.id)
      const visitor = found.people[0]!

      harness.idp.signInAs("admin_a")
      const owners = await windowAt(browser, acmeFront, errors, abort)
      const subject = `person:${globex.id}:${visitor.id}`
      await shareFromWindow(owners, sessionId, visitor.name, "comment", abort, subject)

      const chat = await openSharedChat(visitors, sessionId, "comment", abort)
      await chat.locator("[data-composer-field]").first().fill("hello from Globex")
      await chat.getByRole("button", { name: "Send", exact: true }).click()
      await owners.locator(`[data-session-row="${sessionId}"]`).first().click()
      for (const [page, author] of [
        [owners, visitor.name],
        [visitors, "You"],
      ] as const)
        await page
          .locator("[data-note-comment]")
          .filter({ hasText: `${author} commented: hello from Globex` })
          .waitFor({ timeout: UI_TIMEOUT_MS })

      await changeShareFromWindow(owners, sessionId, subject, "remove", abort)
      await chat
        .getByText("hello from Acme")
        .waitFor({ state: "detached", timeout: UI_TIMEOUT_MS })
      await visitors
        .locator(".shared-with-you-entry")
        .waitFor({ state: "detached", timeout: UI_TIMEOUT_MS })
      assert.deepEqual(errors, [])
    } finally {
      await browser.close()
      await harness.calm()
      await Promise.all(fronts.map((front) => front.close()))
    }
  },
)
