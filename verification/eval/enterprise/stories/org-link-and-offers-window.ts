import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  person,
  story,
  waitFor,
  waitForDirectorySync,
} from "../../src/index.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { realTimer } from "../../src/time.ts"
import { startHostedOrgGateway, writeNativeConfig } from "../guest-topology.ts"
import {
  desktopSignInToOrg,
  forgetOrganizationGateway,
  openDevicesView,
  showTasksView,
  signInHostedSession,
  type HostedSession,
} from "../hosted-window.ts"
import { lookAgain, shareFromWindow } from "../share-window.ts"

const ORGANIZATION = "Acme Robotics"
const UI_TIMEOUT_MS = 30_000
const OFFER_MS = 60_000

export default story(
  {
    rule: "GUEST-006",
    scenario: "org-link-window-and-offer-lifecycle",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway, "world has a gateway")
    writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
    await world.server.restart()
    const gatewayBin = gatewayExecutable(undefined, process.env, repoRoot)
    const owner = await people.owner.app()
    const wallNow = () => world.clock.wallNow()

    const org = await startHostedOrgGateway(
      {
        executable: gatewayBin,
        instance: `eval-org-link-${seed}`,
        environment: { NESSA_ORGANIZATION_NAME: ORGANIZATION },
      },
      abort,
    )
    let teammate: HostedSession | undefined
    try {
      org.idp.member("user_teammate")
      await waitForDirectorySync(org.idp, realTimer())

      const ownerWindow = await people.owner.window(undefined, { host: "desktop" })
      try {
        const page = ownerWindow.page
        await advancedMode(page, abort)
        await closeSettings(page, abort)
        await desktopSignInToOrg(
          page,
          org.url,
          org.idp,
          { user: "user_owner", keep: true },
          abort,
        )

        teammate = await signInHostedSession(
          org.url,
          "user_teammate",
          wallNow,
          "eval-org-link",
        )
        const { organizationId, organizationName } =
          await teammate.client.calls.organization.listKeys()
        const teammateId = teammate.client.productSession!.principalId!
        const { gatewayKey } = await owner.calls.organization.proveGateway({
          organizationId,
          person: teammateId,
        })
        const fromMac = async () =>
          (await teammate!.client.calls.sharing.listShareOffers()).offers.filter(
            (offer) => offer.gatewayKey === gatewayKey,
          )

        await openDevicesView(page, abort)
        const section = page.locator("[data-mac-organization]")
        await waitFor(
          async () =>
            (await section.count()) > 0 &&
            (await section.getAttribute("data-mac-organization")) === "unlinked",
          (ready) => ready,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "Mac organization section to show unlinked",
        )
        await section.locator('[data-mac-organization-action="link"]').click()

        const confirm = page.locator('[data-mac-organization-confirm="link"]')
        await confirm.waitFor({ timeout: 15_000 })
        const dialog = page.locator('[data-slot="dialog"]').first()
        const dialogText = (await dialog.textContent()) ?? ""
        assert.ok(dialogText.includes(organizationName))
        assert.ok(/[0-9a-f]{4} [0-9a-f]{4} [0-9a-f]{4} [0-9a-f]{4}/.test(dialogText))

        await confirm.click()
        await waitFor(
          async () =>
            (await section.count()) > 0 &&
            (await section.getAttribute("data-mac-organization")) === "linked",
          (linked) => linked,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "Mac to link to organization",
        )
        const status = await owner.calls.organization.getLink()
        assert.equal(status.link?.organizationId, organizationId)

        const opening = `org-link opening ${seed}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`org-link reply ${seed}`] }, { do: "end" }],
        })
        await showTasksView(page)
        const switcher = page.locator("[data-workspace-switcher]")
        await switcher.waitFor({ timeout: 15_000 })
        if ((await switcher.getAttribute("data-active-workspace")) !== "local") {
          await switcher.click({ timeout: 15_000 })
          const localOption = page.locator('[data-workspace-option="local"]')
          await localOption.waitFor({ timeout: 15_000 })
          await localOption.click({ timeout: 15_000 })
          await waitFor(
            async () =>
              (await switcher.getAttribute("data-active-workspace")) === "local",
            (isLocal) => isLocal,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "workspace switcher to switch to This Mac",
          )
        }
        await page.keyboard.press("ControlOrMeta+KeyN")
        const home = page.locator(
          "[data-pane-key][data-pane-focused] .workspace-pane-home",
        )
        const field = home.locator("textarea")
        await field.waitFor({ timeout: 15_000 })
        await field.fill(opening)
        await home.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 10_000,
        })

        const conversationId = await waitFor(
          async () => {
            const listed = await owner.calls.sessions.list()
            for (const row of listed.conversations) {
              const view = await owner.calls.sessions.get({
                conversationId: row.conversationId,
              })
              if (
                view.messages.some(
                  (msg) => msg.userText === opening && msg.status === "completed",
                )
              )
                return row.conversationId
            }
            return null
          },
          (id) => typeof id === "string",
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "org-link conversation turn to complete",
        )
        assert.ok(conversationId)

        await shareFromWindow(
          page,
          conversationId,
          teammateId,
          "read",
          abort,
          `person:${organizationId}:${teammateId}`,
        )
        const held = await owner.calls.sharing.listShares({
          resource: {
            kind: "conversation",
            id: conversationId,
          },
        })
        assert.ok(
          held.shares.some(
            (share) =>
              share.subject.id === teammateId &&
              share.subject.organizationId === organizationId,
          ),
        )

        const offers = await waitFor(
          async () => {
            const list = await fromMac()
            return list.length === 1 ? list : null
          },
          (list) => list !== null,
          AbortSignal.any([abort, AbortSignal.timeout(OFFER_MS)]),
          "teammate to receive one offer from linked Mac",
        )
        assert.ok(offers)
        const hostname = (await owner.calls.machines.getOverview()).hub?.hostname
        if (hostname) assert.equal(offers[0]?.title, hostname)

        await lookAgain(page)
        const recheckAt = wallNow()
        await waitFor(
          async () => wallNow() - recheckAt >= 2_000,
          (passed) => passed,
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          "settle window after refocusing Mac",
        )
        assert.equal(
          (await fromMac()).length,
          1,
          "refocusing does not post a duplicate offer",
        )

        await owner.calls.sharing.revokeShare(
          {
            resource: { kind: "conversation", id: conversationId },
            subject: { kind: "person", id: teammateId, organizationId },
          },
          { requestId: `${conversationId}-org-link-stop` },
        )
        await waitFor(
          async () => {
            if ((await fromMac()).length === 0) return true
            await lookAgain(page)
            return false
          },
          (withdrawn) => withdrawn,
          AbortSignal.any([abort, AbortSignal.timeout(OFFER_MS)]),
          "revoked share to withdraw offer from teammate",
        )

        await owner.calls.sharing.setShare(
          {
            resource: { kind: "conversation", id: conversationId },
            subject: { kind: "person", id: teammateId, organizationId },
            access: "read",
          },
          { requestId: `${conversationId}-org-link-again` },
        )
        await waitFor(
          async () => {
            if ((await fromMac()).length === 1) return true
            await lookAgain(page)
            return false
          },
          (reoffered) => reoffered,
          AbortSignal.any([abort, AbortSignal.timeout(OFFER_MS)]),
          "re-sharing to post offer again",
        )

        await openDevicesView(page, abort)
        await section.locator('[data-mac-organization-action="unlink"]').click()
        await page.locator('[data-mac-organization-confirm="unlink"]').click()
        await waitFor(
          async () =>
            (await section.count()) > 0 &&
            (await section.getAttribute("data-mac-organization")) === "unlinked",
          (unlinked) => unlinked,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "Unlink button to unlink Mac",
        )
        await waitFor(
          async () => {
            if ((await fromMac()).length === 0) return true
            await lookAgain(page)
            return false
          },
          (cleared) => cleared,
          AbortSignal.any([abort, AbortSignal.timeout(OFFER_MS)]),
          "unlinking Mac to withdraw remaining offers",
        )
        await showTasksView(page)
      } finally {
        try {
          await owner.calls.organization.unlink().catch(() => {})
          await forgetOrganizationGateway(ownerWindow.page, org.url, abort)
        } finally {
          await ownerWindow.close()
        }
      }
    } finally {
      try {
        teammate?.client.close()
      } catch (error) {
        void error
      }
      await org.close()
    }
  },
)
