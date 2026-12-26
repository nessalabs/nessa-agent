import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  advancedMode,
  gateway,
  mock,
  nessaClient,
  openSettings,
  person,
  story,
  waitFor,
  type HostedIdentityProvider,
  type PersonClient,
} from "../../src/index.ts"
import { HOSTED_OIDC_CLIENT } from "../../src/hosted-oidc.ts"
import { replyTurn } from "../group-turns.ts"
import { signInHostedSession, type HostedSession } from "../hosted-window.ts"
import { newChat } from "../../src/client-steps.ts"

const CLOSE_BOUND_MS = 10_000
const UI_TIMEOUT_MS = 45_000
const FIRST_ADMIN_EMAIL = "first.admin.roster@eval.example"
const ADMIN = "roster_admin"
const STRANGER = "roster_stranger"
const UNVERIFIED = "roster_unverified"
const UNSTATED = "roster_unstated"
const MEMBER = "roster_member"
const SECOND_SUBJECT = "roster_second"
const WITHDRAWN = "roster_withdrawn"

let currentIdp: HostedIdentityProvider | undefined

function refusalCode(promise: Promise<unknown>): Promise<string> {
  return promise.then(
    () => "accepted",
    (error: { code?: string; closeReason?: string; message?: string }) =>
      error.code ?? error.closeReason ?? error.message ?? "error",
  )
}

async function waitingInvites(client: PersonClient) {
  return (await client.organization.listInvites()).items
}

async function nameOf(client: PersonClient, principalId: string) {
  return (await client.sharing.getShareCandidates()).people.find(
    (each) => each.principalId === principalId,
  )?.displayName
}

export default story(
  {
    rule: "IDP-012",
    scenario: "roster-sign-in-and-window-invites",
    needs: ["world.hosted", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.hosted({
        provider: "oidc",
        organization: false,
        groupsClaim: "role",
        environment: {
          NESSA_IDENTITY_MEMBERS: "roster",
          NESSA_IDENTITY_FIRST_ADMIN: FIRST_ADMIN_EMAIL,
        },
        onIdp: (handle) => {
          currentIdp = handle
        },
      }),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const sessions: HostedSession[] = []
    try {
      assert.ok(world.gateway, "world has a hosted gateway")
      assert.ok(currentIdp, "hosted gateway exposed its identity provider")
      const idp = currentIdp
      const gatewayUrl = world.gateway.url
      const origin = new URL(gatewayUrl).origin
      const wallNow = () => world.clock.wallNow()

      const tag = `r${seed}`
      const invited = `invited.member.${tag}@roster.example`
      const invitedAsTyped = `Invited.Member.${tag.toUpperCase()}@Roster.Example`
      const withdrawn = `withdrawn.${tag}@roster.example`
      const invitedName = `Morgan Invited ${tag}`
      const adminName = `Avery Provider ${tag}`

      idp.person(ADMIN, { email: FIRST_ADMIN_EMAIL, name: adminName })
      idp.person(STRANGER, {
        email: `stranger.${tag}@roster.example`,
        name: "Sam Stranger",
      })
      idp.person(UNVERIFIED, { email: invited, emailVerified: false })
      idp.person(UNSTATED, { email: invited, emailVerified: "absent" })
      idp.person(MEMBER, {
        email: invited.toUpperCase(),
        name: "Morgan Provider",
        groups: ["admin"],
      })
      idp.person(SECOND_SUBJECT, { email: invited })
      idp.person(WITHDRAWN, { email: withdrawn })

      const described = await fetch(`${gatewayUrl}/.well-known/nessa-identity`)
      assert.equal(described.status, 200)
      const discovery = (await described.json()) as {
        issuer?: string
        clientId?: string
        scopes?: readonly string[]
        authorizeParameters?: readonly unknown[]
      }
      assert.equal(discovery.issuer, idp.issuer)
      assert.equal(discovery.clientId, HOSTED_OIDC_CLIENT)
      assert.deepEqual(discovery.scopes, ["openid", "profile", "email", "offline_access"])
      assert.equal(discovery.authorizeParameters?.length ?? 0, 0)

      const expectRefused = async (user: string, label: string) => {
        const result = await signInHostedSession(
          gatewayUrl,
          user,
          wallNow,
          "eval-roster-refused",
        ).then(
          (session) => {
            session.client.close()
            return "admitted"
          },
          () => "refused",
        )
        assert.equal(result, "refused", `${label} is refused`)
      }

      await expectRefused(STRANGER, "stranger before first admin signs in")

      const admin = await signInHostedSession(gatewayUrl, ADMIN, wallNow, "eval-roster")
      sessions.push(admin)
      const adminId = admin.client.productSession!.principalId!
      assert.ok(adminId.startsWith("pe_"))
      const membership = await admin.client.organization.getMembershipSource()
      assert.equal(membership.source, "roster")
      assert.deepEqual(await waitingInvites(admin.client), [])
      assert.equal(await nameOf(admin.client, adminId), adminName)
      await expectRefused(STRANGER, "stranger with no invite")

      const { inviteId } = await admin.client.organization.createInvite({
        email: invitedAsTyped,
        role: "member",
        displayName: invitedName,
      })
      const listed = await waitingInvites(admin.client)
      assert.equal(listed.length, 1)
      assert.equal(listed[0]?.inviteId, inviteId)
      assert.equal(listed[0]?.email, invited)
      assert.equal(listed[0]?.role, "member")
      assert.equal(listed[0]?.displayName, invitedName)
      assert.equal(listed[0]?.invitedBy, adminId)

      await expectRefused(UNVERIFIED, "unverified email")
      await expectRefused(UNSTATED, "missing email_verified")
      assert.equal((await waitingInvites(admin.client)).length, 1)

      idp.issueRefreshTokens(false)
      let member: HostedSession
      try {
        member = await signInHostedSession(gatewayUrl, MEMBER, wallNow, "eval-roster")
      } finally {
        idp.issueRefreshTokens(true)
      }
      sessions.push(member)
      const memberId = member.client.productSession!.principalId!
      assert.equal((await member.signIn.tokens())?.refreshToken, undefined)
      assert.notEqual(memberId, adminId)
      assert.ok(memberId.startsWith("pe_"))
      assert.equal(await nameOf(admin.client, memberId), invitedName)
      assert.deepEqual(await waitingInvites(admin.client), [])
      await expectRefused(SECOND_SUBJECT, "second subject with already-used invite")

      assert.equal(
        await refusalCode(
          member.client.organization.createInvite({
            email: `other.${tag}@roster.example`,
            role: "member",
          }),
        ),
        "not_allowed",
      )

      const conversationId = randomUUID()
      await newChat(member.client, {
        sessionId: conversationId,
        agent: agents.codex.kind,
      })
      const firstPrompt = `roster member turn ${seed}`
      await replyTurn({
        client: member.client,
        agent: agents.codex,
        conversationId,
        prompt: firstPrompt,
        reply: `roster answer ${seed}`,
        abort,
      })

      const preRemovalToken = idp.token(MEMBER)
      await admin.client.organization.removePerson({ principalId: memberId })
      await waitFor(
        async () => member.closedAt !== undefined,
        (closed) => closed,
        AbortSignal.any([abort, AbortSignal.timeout(CLOSE_BOUND_MS)]),
        "removed roster member session to close",
      )
      assert.equal(member.closedBy, "authorization_lost")
      assert.equal(member.closeCode, 4004)
      assert.equal(admin.closedAt, undefined)
      await expectRefused(MEMBER, "removed member signing in again")

      const { connectWindow } = await nessaClient()
      const late = await connectWindow({
        stage: "ci",
        url: gatewayUrl.replace(/^http/, "ws"),
        role: "surface",
        surface: { kind: "panel", instance: "eval-roster-removed" },
        client: { id: "eval-roster-removed", version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: preRemovalToken },
      }).then(
        (client) => {
          client.close()
          return "admitted"
        },
        () => "refused",
      )
      assert.equal(late, "refused", "pre-removal token is refused")

      await admin.client.organization.restorePerson({
        principalId: memberId,
        role: "member",
      })
      const restored = await signInHostedSession(
        gatewayUrl,
        MEMBER,
        wallNow,
        "eval-roster-restored",
      )
      sessions.push(restored)
      assert.equal(restored.client.productSession?.principalId, memberId)
      const kept = await restored.client.sessions.get({ sessionId: conversationId })
      assert.ok(kept.messages.some((each) => each.userText === firstPrompt))
      await replyTurn({
        client: restored.client,
        agent: agents.codex,
        conversationId,
        prompt: `roster restored turn ${seed}`,
        reply: `roster restored reply ${seed}`,
        abort,
      })

      assert.equal(
        await refusalCode(
          admin.client.organization.removePerson({ principalId: adminId }),
        ),
        "person_last_admin",
      )
      assert.equal(
        await refusalCode(
          admin.client.organization.setPersonRole({
            principalId: adminId,
            role: "member",
          }),
        ),
        "person_last_admin",
      )
      assert.equal(admin.closedAt, undefined)

      await admin.client.organization.setPersonRole({
        principalId: memberId,
        role: "admin",
      })
      await waitFor(
        async () =>
          (await refusalCode(restored.client.organization.getMembershipSource())) ===
          "accepted",
        (promoted) => promoted,
        AbortSignal.any([abort, AbortSignal.timeout(CLOSE_BOUND_MS)]),
        "promoted member to gain admin access",
      )
      assert.equal(
        await refusalCode(
          restored.client.organization.setPersonRole({
            principalId: adminId,
            role: "member",
          }),
        ),
        "accepted",
      )
      assert.equal(
        await refusalCode(
          restored.client.organization.removePerson({ principalId: memberId }),
        ),
        "person_last_admin",
      )
      await restored.client.organization.setPersonRole({
        principalId: adminId,
        role: "admin",
      })
      await waitFor(
        async () =>
          (await refusalCode(admin.client.organization.getMembershipSource())) ===
          "accepted",
        (restoredAdmin) => restoredAdmin,
        AbortSignal.any([abort, AbortSignal.timeout(CLOSE_BOUND_MS)]),
        "re-promoted original admin to regain admin access",
      )

      const taken = await admin.client.organization.createInvite({
        email: withdrawn,
        role: "member",
      })
      await admin.client.organization.revokeInvite({ inviteId: taken.inviteId })
      assert.deepEqual(await waitingInvites(admin.client), [])
      await expectRefused(WITHDRAWN, "person whose invite was withdrawn")

      const ownerWindow = await people.owner.window()
      try {
        const browser = ownerWindow.page.context().browser()
        assert.ok(browser, "Chromium browser is available")
        const context = await browser.newContext({
          viewport: ownerWindow.page.viewportSize() ?? undefined,
        })
        try {
          const root = (await admin.client.organization.listGroups()).items.find(
            (group) => group.parentId === null,
          )
          assert.ok(root, "organization root team exists")
          const typed = `Window.Invited.${tag.toUpperCase()}@Roster.Example`
          const stored = typed.toLowerCase()
          idp.signInAs(ADMIN)

          const page = await context.newPage()
          await page.goto(`${origin}/`, {
            waitUntil: "domcontentloaded",
            timeout: 60_000,
          })
          await waitFor(
            async () => {
              const at = new URL(page.url())
              if (at.origin !== origin || at.searchParams.has("code")) return false
              const status = await page
                .evaluate(
                  async () =>
                    (
                      await fetch("/browser/check", {
                        method: "POST",
                        headers: { "x-nessa-browser": "1" },
                      })
                    ).status,
                )
                .catch(() => 0)
              return status === 204
            },
            (ready) => ready,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "roster web window to sign in as admin",
          )

          await advancedMode(page, abort)
          await openSettings(page, abort, "Teams")
          await page
            .locator(".settings-teams .teams-list")
            .getByText(root.name, { exact: true })
            .first()
            .click({ timeout: 15_000 })

          const inviteButton = page.getByRole("button", { name: "Invite someone" })
          await inviteButton.waitFor({ timeout: 15_000 })
          await inviteButton.click({ timeout: 15_000 })

          const sendButton = page.getByRole("button", { name: "Invite", exact: true })
          assert.equal(await sendButton.isDisabled(), true)

          const emailField = page.getByRole("textbox", { name: "Email" })
          await emailField.fill("not an address", { timeout: 15_000 })
          await emailField.press("Enter", { timeout: 15_000 })
          await page
            .locator('[data-slot="dialog"] .teams-refusal', { hasText: "can’t be used" })
            .waitFor({ timeout: 15_000 })
          assert.equal(await emailField.inputValue(), "not an address")

          await emailField.fill(typed, { timeout: 15_000 })
          await page
            .getByRole("textbox", { name: "Name" })
            .fill(`Window ${tag}`, { timeout: 15_000 })
          await page
            .getByRole("button", { name: "Role: Member" })
            .click({ timeout: 15_000 })
          await page
            .getByRole("menuitemradio", { name: "Admin" })
            .click({ timeout: 15_000 })
          await sendButton.click({ timeout: 15_000 })

          const row = page.locator("[data-invite-row]", { hasText: stored })
          await row.waitFor({ timeout: 15_000 })
          assert.ok(((await row.textContent()) ?? "").includes("Admin · 14 days left"))

          const windowInvites = (await waitingInvites(admin.client)).filter(
            (each) => each.email === stored,
          )
          assert.equal(windowInvites.length, 1)
          assert.equal(windowInvites[0]?.role, "admin")
          assert.equal(windowInvites[0]?.displayName, `Window ${tag}`)

          await row
            .getByRole("button", { name: `Withdraw the invite for ${stored}` })
            .click({ timeout: 15_000 })
          await waitFor(
            async () =>
              (await row.count()) === 0 &&
              !(await waitingInvites(admin.client)).some((each) => each.email === stored),
            (gone) => gone,
            AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
            "withdrawn invite to disappear from window and gateway",
          )
          await waitFor(
            async () => inviteButton.isEnabled(),
            (enabled) => enabled,
            AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
            "Invite someone button to return to rest after withdrawal",
          )
        } finally {
          await context.close()
        }
      } finally {
        await ownerWindow.close()
      }

      assert.equal(admin.closedAt, undefined)
      assert.equal(restored.closedAt, undefined)
    } finally {
      currentIdp = undefined
      for (const session of sessions) {
        try {
          session.client.close()
        } catch (error) {
          void error
        }
      }
    }
  },
)
