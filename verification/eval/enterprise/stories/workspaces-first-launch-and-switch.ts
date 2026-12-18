import assert from "node:assert/strict"
import { join } from "node:path"
import {
  closeSettings,
  gateway,
  openSettings,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { startHostedOrgGateway, writeNativeConfig } from "../guest-topology.ts"
import {
  completeAddOrganizationSignIn,
  signInHostedSession,
  type HostedSession,
} from "../hosted-window.ts"

const ORGANIZATION = "Acme Robotics"
const FIRST_ADMIN_EMAIL = "first.admin.workspaces@eval.example"
const ADMIN_USER = "user_workspaces_admin"
const UI_TIMEOUT_MS = 30_000

export default story(
  {
    rule: "WORKSP-006",
    scenario: "first-launch-join-invite-switch",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "world.window.host",
    ],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ world, people, seed, abort }) => {
    assert.ok(world.gateway, "world has a local gateway")
    writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
    await world.server.restart()

    const gatewayBin =
      process.env.NESSA_EVAL_BINARY ??
      process.env.MCP_LIVE_NESSA ??
      join(repoRoot, "target/debug/nessa")
    const wallNow = () => world.clock.wallNow()

    const org = await startHostedOrgGateway(
      {
        executable: gatewayBin,
        instance: `eval-workspaces-${seed}`,
        oidc: {
          provider: "oidc",
          organization: false,
          groupsClaim: "role",
        },
        environment: {
          NESSA_ORGANIZATION_NAME: ORGANIZATION,
          NESSA_IDENTITY_MEMBERS: "roster",
          NESSA_IDENTITY_FIRST_ADMIN: FIRST_ADMIN_EMAIL,
        },
      },
      abort,
    )

    let adminSession: HostedSession | undefined
    let stopFresh: (() => void) | undefined
    try {
      org.idp.person(ADMIN_USER, {
        email: FIRST_ADMIN_EMAIL,
        name: "Workspace Admin",
      })
      adminSession = await signInHostedSession(
        org.url,
        ADMIN_USER,
        wallNow,
        `eval-workspaces-${seed}`,
      )
      stopFresh = adminSession.signIn.keepFresh(adminSession.client.auth)

      for (const engine of ["chromium", "webkit"] as const) {
        const ownerWindow = await people.owner.window(engine, {
          host: "desktop",
          firstLaunch: true,
        })
        const { page } = ownerWindow
        const consoleErrors: string[] = []
        page.on("console", (msg) => {
          if (msg.type() === "error") consoleErrors.push(msg.text())
        })

        try {
          await page
            .locator('[data-cover="connecting"]')
            .waitFor({ state: "detached", timeout: UI_TIMEOUT_MS })
          const cover = page.locator('[data-cover="workspace-first-launch"]')
          await cover.waitFor({ timeout: UI_TIMEOUT_MS })
          const joinCard = cover.locator('[data-first-launch-choice="organization"]')
          const localCard = cover.locator('[data-first-launch-choice="local"]')
          await joinCard.waitFor({ timeout: UI_TIMEOUT_MS })
          await localCard.waitFor({ timeout: UI_TIMEOUT_MS })
          assert.ok(
            ((await joinCard.textContent()) ?? "").includes("Join my organization"),
            "first-launch cover offers Join my organization",
          )
          assert.ok(
            ((await localCard.textContent()) ?? "").includes("Work on this Mac"),
            "first-launch cover offers Work on this Mac",
          )

          const coverMetrics = await cover.evaluate((el) => {
            const rect = el.getBoundingClientRect()
            return {
              opacity: getComputedStyle(el).opacity,
              top: rect.top,
              left: rect.left,
              width: rect.width,
              height: rect.height,
              viewportWidth: window.innerWidth,
              viewportHeight: window.innerHeight,
            }
          })
          assert.equal(coverMetrics.opacity, "1", "first-launch cover is opaque")
          assert.ok(
            coverMetrics.top <= 1 &&
              coverMetrics.left <= 1 &&
              coverMetrics.width >= coverMetrics.viewportWidth - 1 &&
              coverMetrics.height >= coverMetrics.viewportHeight - 1,
            `first-launch cover covers viewport: ${JSON.stringify(coverMetrics)}`,
          )

          await joinCard.click()
          await completeAddOrganizationSignIn(page, org.url, org.idp, ADMIN_USER, abort)

          await waitFor(
            async () => (await cover.count()) === 0,
            (closed) => closed,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "first-launch cover to close after joining organization",
          )

          const switcher = page.locator("[data-workspace-switcher]")
          await waitFor(
            async () => {
              if ((await switcher.count()) === 0) return null
              const activeId = await switcher.getAttribute("data-active-workspace")
              if (!activeId || activeId === "local") return null
              return activeId
            },
            (id) => id !== null,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "workspace switcher to activate joined organization",
          )
          const orgGatewayId = await switcher.getAttribute("data-active-workspace")
          assert.ok(
            orgGatewayId && orgGatewayId !== "local",
            "active workspace is the joined organization",
          )
          const orgWorkspaceLabel = (
            (await switcher.locator(".workspace-switcher-label").textContent()) ?? ""
          ).trim()
          assert.ok(
            orgWorkspaceLabel.length > 0 && orgWorkspaceLabel !== "This Mac",
            `workspace switcher displays organization workspace name: ${orgWorkspaceLabel}`,
          )

          const stepAbort = () =>
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)])

          await openSettings(page, stepAbort(), "Appearance")
          const settingsBadge = page.locator(
            `[data-settings-workspace="${orgGatewayId}"]`,
          )
          await settingsBadge.waitFor({ timeout: UI_TIMEOUT_MS })
          assert.ok(
            ((await settingsBadge.textContent()) ?? "").includes(orgWorkspaceLabel),
            "Settings header badge displays active organization workspace name",
          )
          const deviceGroup = page
            .locator('.settings-nav-group[data-settings-kind="device"]')
            .first()
          const workspaceGroup = page
            .locator('.settings-nav-group[data-settings-kind="workspace"]')
            .first()
          await deviceGroup.waitFor({ timeout: UI_TIMEOUT_MS })
          await workspaceGroup.waitFor({ timeout: UI_TIMEOUT_MS })
          assert.equal(
            ((await deviceGroup.textContent()) ?? "").trim(),
            "This device",
            "Settings nav labels This device section",
          )
          assert.ok(
            ((await workspaceGroup.textContent()) ?? "").includes(orgWorkspaceLabel),
            "Settings nav labels Workspace section with active organization name",
          )

          await openSettings(page, stepAbort(), "People")
          const heading = page.locator("#settings-heading")
          await waitFor(
            async () =>
              ((await heading.textContent()) ?? "").trim() ===
              `People in ${orgWorkspaceLabel}`,
            (matched) => matched,
            stepAbort(),
            `Settings heading to show People in ${orgWorkspaceLabel}`,
          )

          const inviteButton = page.getByRole("button", { name: "Invite…" })
          await inviteButton.waitFor({ timeout: UI_TIMEOUT_MS })
          await inviteButton.click({ timeout: 15_000 })

          const invitedEmail = `teammate.${engine}.${seed}@workspaces.example`
          const invitedName = `Teammate ${engine} ${seed}`
          await page
            .getByRole("textbox", { name: "Email" })
            .fill(invitedEmail, { timeout: 15_000 })
          await page
            .getByRole("textbox", { name: "Name" })
            .fill(invitedName, { timeout: 15_000 })
          await page
            .getByRole("button", { name: "Invite", exact: true })
            .click({ timeout: 15_000 })

          await page
            .locator("[data-people-page]")
            .getByText(/^Invited/)
            .first()
            .click({ timeout: 15_000 })
          const inviteRow = page.locator("[data-invite-row]", { hasText: invitedEmail })
          await inviteRow.waitFor({ timeout: UI_TIMEOUT_MS })

          const hostedInvites = await waitFor(
            async () => {
              const listed = (await adminSession!.client.people.invites()).invites
              return listed.filter((each) => each.email === invitedEmail)
            },
            (matches) => matches.length === 1,
            stepAbort(),
            `hosted gateway invite list to contain ${invitedEmail}`,
          )
          assert.equal(hostedInvites.length, 1)
          assert.equal(hostedInvites[0]?.email, invitedEmail)
          assert.equal(hostedInvites[0]?.displayName, invitedName)

          await closeSettings(page, stepAbort())
          await switcher.click({ timeout: 15_000 })
          const localOption = page.locator('[data-workspace-option="local"]')
          await localOption.waitFor({ timeout: 15_000 })
          await localOption.click({ timeout: 15_000 })

          await waitFor(
            async () =>
              (await switcher.getAttribute("data-active-workspace")) === "local",
            (isLocal) => isLocal,
            stepAbort(),
            "workspace switcher to switch to This Mac",
          )
          assert.equal(
            (
              (await switcher.locator(".workspace-switcher-label").textContent()) ?? ""
            ).trim(),
            "This Mac",
            "workspace switcher displays This Mac",
          )

          await openSettings(page, stepAbort(), "People")
          await page.locator('[data-settings-workspace="local"]').waitFor({
            timeout: UI_TIMEOUT_MS,
          })
          const localPeople = page.locator("[data-local-workspace-people]")
          await localPeople.waitFor({ timeout: UI_TIMEOUT_MS })
          assert.equal(
            await page.getByRole("button", { name: /^Invite/ }).count(),
            0,
            "People on This Mac shows no Invite action",
          )
          const localPeopleText = (await localPeople.textContent()) ?? ""
          assert.ok(
            localPeopleText.includes("This Mac is just for you.") &&
              localPeopleText.includes("Join an organization to invite people."),
            `People on This Mac explains why invites are unavailable: ${localPeopleText}`,
          )
          await localPeople.locator("[data-join-organization]").waitFor({
            timeout: 15_000,
          })

          await openSettings(page, stepAbort(), "Appearance")
          assert.equal(
            ((await page.locator("#settings-heading").textContent()) ?? "").trim(),
            "Appearance",
            "This device Appearance page remains intact on This Mac",
          )

          await closeSettings(page, stepAbort())
          await switcher.click({ timeout: 15_000 })
          const orgOption = page.locator(`[data-workspace-option="${orgGatewayId}"]`)
          await orgOption.waitFor({ timeout: 15_000 })
          await orgOption.click({ timeout: 15_000 })

          await waitFor(
            async () =>
              (await switcher.getAttribute("data-active-workspace")) === orgGatewayId,
            (switchedBack) => switchedBack,
            stepAbort(),
            "workspace switcher to switch back to organization without signing in again",
          )
          assert.equal(
            await page.locator('[data-devices-page="add-organization"]').count(),
            0,
            "switching back to organization does not prompt to sign in again",
          )
          assert.equal(
            await cover.count(),
            0,
            "switching back to organization does not reopen first-launch cover",
          )

          await openSettings(page, stepAbort(), "People")
          await waitFor(
            async () =>
              ((await heading.textContent()) ?? "").trim() ===
              `People in ${orgWorkspaceLabel}`,
            (matched) => matched,
            stepAbort(),
            `Settings heading to show People in ${orgWorkspaceLabel} after switching back`,
          )
          await page
            .locator("[data-people-page]")
            .getByText(/^Invited/)
            .first()
            .click({ timeout: 15_000 })
          await page
            .locator("[data-invite-row]", { hasText: invitedEmail })
            .waitFor({ timeout: UI_TIMEOUT_MS })

          await closeSettings(page, stepAbort())

          assert.deepEqual(
            ownerWindow.errors(),
            [],
            "workspaces first-launch and switch flow produces zero page errors",
          )
          assert.deepEqual(
            consoleErrors,
            [],
            "workspaces first-launch and switch flow produces zero console errors",
          )
        } finally {
          await ownerWindow.close()
        }
      }
    } finally {
      try {
        stopFresh?.()
      } catch (error) {
        void error
      }
      try {
        adminSession?.client.close()
      } catch (error) {
        void error
      }
      await org.close()
    }
  },
)
