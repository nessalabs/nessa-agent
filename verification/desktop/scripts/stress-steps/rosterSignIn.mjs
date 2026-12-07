import { randomUUID } from "node:crypto"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { log } from "../lib/cli.mjs"
import { FAKE_OIDC_CLIENT } from "../lib/fake-oidc.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { refusalOf, startHostedGateway } from "../lib/hosted-gateway.mjs"
import { css, storage } from "../lib/selectors.mjs"
import { explain, prompt, turnText } from "../lib/stress-shared.mjs"
import { openTeams } from "./teams.mjs"

export const plan = {
  knob: "rosterSignIns",
  default: 1,
  what: "times a hosted gateway keeps its own invite list for a plain OpenID Connect provider that sends no organization and no role (NESSA_IDENTITY_MEMBERS=roster): the first admin the settings name signs in as an admin and person.membership answers roster; a stranger with a valid token and a person whose invited email is unverified or carries no email_verified are refused; an admin invites a mixed-case address, person.invites lists it lower-cased, the invited person signs in with no refresh token as a member under the invited name whatever role their token claims, and the invite is used up, so a second subject with the same address is refused; the member is refused person.invite as forbidden, runs a scripted turn in a chat, and is removed while signed in: the socket closes 4004 authorization_lost, nobody else's does, and a new sign-in is refused; person.restore lets them back in as the same principal with their chat; person.setRole makes them an admin; the only admin can neither remove themselves nor make themselves a member (person_last_admin), can once there is a second admin, and the one left alone is then refused the same way; a withdrawn invite lets nobody in; and in the window the gateway serves, signed in as the admin, Settings › Teams › the organization offers Invite someone (+ on People): an address typed there with a name and the Admin role is listed under Invited and by person.invites lower-cased with that role, Invite stays disabled with no address, text that is no address is sent with Enter and comes back as the gateway's refusal with what was typed kept, and Withdraw takes the row and the invite away",
  after: 371,
}

const DISCOVERY = "/.well-known/nessa-identity"
const SCOPES = ["openid", "profile", "email", "offline_access"]
const REFUSED = "unauthorized"
const AUTHORIZATION_LOST = { reason: "authorization_lost", code: 4004 }
const CLOSE_BOUND_MS = 10_000

const ADMIN = "roster_admin"
const STRANGER = "roster_stranger"
const UNVERIFIED = "roster_unverified"
const UNSTATED = "roster_unstated"
const MEMBER = "roster_member"
const SECOND_SUBJECT = "roster_second_subject"
const WITHDRAWN = "roster_withdrawn"

async function attempt(hosted, user) {
  try {
    const session = await hosted.signIn(user)
    session.closeCode = undefined
    session.client.onConnectionStateChange((state) => {
      if (state.status === "closed" && session.closeCode === undefined)
        session.closeCode = state.error?.code
    })
    return { session }
  } catch (error) {
    return { refused: refusalOf(error) ?? `failed: ${explain(error)}` }
  }
}

async function expectRefused(hosted, user, who, failures) {
  const tried = await attempt(hosted, user)
  if (tried.session) {
    failures.push(
      `${who} was let in as ${tried.session.client.productSession.principalId}`,
    )
    tried.session.client.close()
  } else if (tried.refused !== REFUSED)
    failures.push(`${who} was answered ${tried.refused}, not ${REFUSED}`)
}

async function expectAdmitted(hosted, user, who, failures) {
  const tried = await attempt(hosted, user)
  if (!tried.session) failures.push(`${who} was refused: ${tried.refused}`)
  return tried.session
}

const refusalCode = (call) =>
  call.then(
    () => "accepted",
    (error) => error?.code ?? explain(error),
  )

async function nameOf(client, principalId) {
  const { people } = await client.shares.candidates()
  return people.find((each) => each.principalId === principalId)?.displayName
}

async function waitingInvites(client) {
  const invites = []
  let after
  do {
    const page = await client.people.invites(after)
    invites.push(...page.invites)
    after = page.next
  } while (after)
  return invites
}

async function scriptedTurn(client, conversationId, text, failures, who) {
  await client.conversation.submit(client.conversation.prepare(conversationId, text))
  const turn = await waitFor(async () => {
    const view = await client.conversation.read(conversationId)
    const sent = view.messages?.find((each) => each.userText === text)
    return sent?.status === "completed" ? sent : null
  }, 60_000)
  if (!turn) failures.push(`${who}'s turn "${text}" never completed`)
  else if (!turnText(turn).includes(text))
    failures.push(`${who}'s turn answered ${JSON.stringify(turnText(turn))}`)
  return Boolean(turn)
}

async function windowInvites(run, hosted, admin, tag, failures) {
  const typed = `Window.Invite.${tag.toUpperCase()}@Roster.Example`
  const stored = typed.toLowerCase()
  const origin = new URL(hosted.gateway.url).origin
  const root = (await admin.groups.list()).groups[0]
  hosted.idp.signInAs(ADMIN)
  const browser = run.page.context().browser()
  const context = await browser.newContext({ viewport: run.page.viewportSize() })
  try {
    await context.addInitScript(
      ([key, value]) => window.localStorage.setItem(key, value),
      [storage.appMode, JSON.stringify({ mode: "advanced", picks: {} })],
    )
    const page = await context.newPage()
    await page.goto(`${origin}/`, { waitUntil: "domcontentloaded", timeout: 60_000 })
    const ready = await page
      .locator(css.composer)
      .first()
      .waitFor({ timeout: 60_000 })
      .then(
        () => true,
        () => false,
      )
    if (!ready) {
      failures.push(
        `the roster gateway's window did not sign the admin in (${page.url()})`,
      )
      return
    }
    await openTeams(page)
    await page
      .locator(".settings-teams .teams-list")
      .getByText(root.name, { exact: true })
      .first()
      .click({ timeout: 15_000 })
    const invite = page.getByRole("button", { name: "Invite someone" })
    if (
      !(await invite.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("the organization's team page offers no Invite someone to an admin")
      return
    }
    await invite.click()
    const send = page.getByRole("button", { name: "Invite", exact: true })
    if (!(await send.isDisabled()))
      failures.push("Invite is offered for no address at all")
    await page.getByRole("textbox", { name: "Email" }).fill("not an address")
    await page.getByRole("textbox", { name: "Email" }).press("Enter")
    if (
      !(await page
        .locator(".teams-invite-note[data-refusal]", { hasText: "can’t be used" })
        .waitFor({ timeout: 15_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push("the gateway's refusal of text that is no address is not said")
    if (
      (await page.getByRole("textbox", { name: "Email" }).inputValue()) !==
      "not an address"
    )
      failures.push("a refused invite did not keep what was typed")
    await page.getByRole("textbox", { name: "Email" }).fill(typed)
    await page.getByRole("textbox", { name: "Name" }).fill(`Window ${tag}`)
    await page.getByRole("radio", { name: /^Admin/ }).click()
    await send.click()
    const row = page.locator("[data-invite-row]", { hasText: stored })
    if (
      !(await row.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("an invite sent from the window is not listed under Invited")
    else if (!(await row.textContent())?.includes("Admin · 14 days left"))
      failures.push(`the invited row reads ${JSON.stringify(await row.textContent())}`)
    if (run.evidence)
      await page
        .screenshot({ path: join(run.evidence, `roster-window-invited-${tag}.png`) })
        .catch(() => {})
    const listed = (await waitingInvites(admin)).filter((each) => each.email === stored)
    if (
      listed.length !== 1 ||
      listed[0].role !== "admin" ||
      listed[0].displayName !== `Window ${tag}`
    )
      failures.push(`the window's invite is stored as ${JSON.stringify(listed)}`)
    await row.getByRole("button", { name: `Withdraw the invite for ${stored}` }).click()
    const gone = await waitFor(
      async () =>
        (await row.count()) === 0 &&
        !(await waitingInvites(admin)).some((each) => each.email === stored),
      15_000,
    )
    if (!gone) failures.push("Withdraw in the window left the invite waiting")
    else if (!(await waitFor(() => invite.isEnabled(), 15_000)))
      failures.push("the window never came to rest after a withdrawal")
  } finally {
    await context.close()
  }
}

export default async function rosterSignInStep(run, step, failures) {
  const tag = `r${step.index ?? 0}.s${run.knobs.seed}`
  const firstAdmin = `first.admin.${tag}@roster.example`
  const invited = `invited.member.${tag}@roster.example`
  const invitedAsTyped = `Invited.Member.${tag.toUpperCase()}@Roster.Example`
  const withdrawn = `withdrawn.${tag}@roster.example`
  const invitedName = `Morgan Invited ${tag}`
  const adminName = `Avery Provider ${tag}`

  const hosted = await startHostedGateway(run, {
    instance: `roster-sign-in-${step.index ?? 0}`,
    web: run.stack.webDirectory ?? undefined,
    provider: "oidc",
    identity: { organization: false, groupsClaim: "role" },
    environment: {
      NESSA_IDENTITY_MEMBERS: "roster",
      NESSA_IDENTITY_FIRST_ADMIN: firstAdmin,
    },
  })
  const { idp, gateway } = hosted
  idp.person(ADMIN, { email: firstAdmin, name: adminName })
  idp.person(STRANGER, { email: `stranger.${tag}@roster.example`, name: "Sam Stranger" })
  idp.person(UNVERIFIED, { email: invited, emailVerified: false })
  idp.person(UNSTATED, { email: invited, emailVerified: "absent" })
  idp.person(MEMBER, {
    email: invited.toUpperCase(),
    name: "Morgan Provider",
    groups: ["admin"],
  })
  idp.person(SECOND_SUBJECT, { email: invited })
  idp.person(WITHDRAWN, { email: withdrawn })
  const measured = {}
  try {
    const described = await fetch(`${gateway.url}${DISCOVERY}`)
    const discovery = described.ok ? await described.json() : undefined
    if (
      discovery?.issuer !== idp.issuer ||
      discovery?.clientId !== FAKE_OIDC_CLIENT ||
      JSON.stringify(discovery?.scopes) !== JSON.stringify(SCOPES) ||
      discovery?.authorizeParameters?.length
    )
      failures.push(
        `the roster gateway describes its sign-in as ${JSON.stringify(discovery)}`,
      )

    await expectRefused(hosted, STRANGER, "a stranger before anyone signed in", failures)
    const admin = await expectAdmitted(hosted, ADMIN, "the first admin", failures)
    if (!admin) return
    const adminId = admin.client.productSession.principalId
    if (!adminId?.startsWith("ext_principal_"))
      failures.push(`the first admin became principal ${adminId}`)
    const membership = await admin.client.people.membership().catch(explain)
    if (membership?.source !== "roster")
      failures.push(
        `person.membership answered the first admin ${JSON.stringify(membership)}`,
      )
    const seeded = await waitingInvites(admin.client)
    if (seeded.length)
      failures.push(
        `the first admin's invite outlived their sign-in: ${JSON.stringify(seeded)}`,
      )
    if ((await nameOf(admin.client, adminId)) !== adminName)
      failures.push(
        `the first admin is named ${await nameOf(admin.client, adminId)}, not the provider's ${adminName}`,
      )
    await expectRefused(hosted, STRANGER, "a stranger with no invite", failures)

    const { inviteId } = await admin.client.people.invite(
      invitedAsTyped,
      "member",
      invitedName,
    )
    const listed = await waitingInvites(admin.client)
    const invite = listed[0]
    if (
      listed.length !== 1 ||
      invite.inviteId !== inviteId ||
      invite.email !== invited ||
      invite.role !== "member" ||
      invite.displayName !== invitedName ||
      invite.invitedBy !== adminId
    )
      failures.push(
        `person.invites lists ${JSON.stringify(listed)} after inviting ${invitedAsTyped}`,
      )
    await expectRefused(
      hosted,
      UNVERIFIED,
      "a person whose invited email is not verified",
      failures,
    )
    await expectRefused(
      hosted,
      UNSTATED,
      "a person whose token has no email_verified",
      failures,
    )
    if ((await waitingInvites(admin.client)).length !== 1)
      failures.push("a refused sign-in used up the invite")

    idp.issueRefreshTokens(false)
    const member = await expectAdmitted(hosted, MEMBER, "the invited person", failures)
    idp.issueRefreshTokens(true)
    if (!member) return
    const memberId = member.client.productSession.principalId
    if ((await member.signIn.tokens())?.refreshToken !== undefined)
      failures.push("the provider issued a refresh token it was told to leave out")
    if (memberId === adminId || !memberId?.startsWith("ext_principal_"))
      failures.push(`the invited person became principal ${memberId}`)
    if ((await nameOf(admin.client, memberId)) !== invitedName)
      failures.push(
        `the invited person is named ${await nameOf(admin.client, memberId)}, not the invite's ${invitedName}`,
      )
    const left = await waitingInvites(admin.client)
    if (left.length)
      failures.push(`the invite outlived the sign-in it let in: ${JSON.stringify(left)}`)
    await expectRefused(
      hosted,
      SECOND_SUBJECT,
      "a second subject with the used invite's email",
      failures,
    )
    const asMember = await refusalCode(
      member.client.people.invite(`other.${tag}@roster.example`, "member"),
    )
    if (asMember !== "forbidden")
      failures.push(
        `a member whose token claims the admin role invited someone: ${asMember}`,
      )

    const conversationId = randomUUID()
    await member.client.conversation.create({ conversationId, agent: run.stack.agent })
    const said = prompt(run, STRESS.reply, step, " roster member")
    await scriptedTurn(
      member.client,
      conversationId,
      said,
      failures,
      "the invited member",
    )

    const before = idp.token(MEMBER)
    const removedAt = Date.now()
    await admin.client.people.remove(memberId)
    if (!(await hosted.closed(member, CLOSE_BOUND_MS)))
      failures.push("a member an admin removed kept their session")
    else if (
      member.closedBy !== AUTHORIZATION_LOST.reason ||
      member.closeCode !== AUTHORIZATION_LOST.code
    )
      failures.push(
        `a removed member's session closed ${member.closeCode} ${member.closedBy}`,
      )
    measured.removalClosedMs = (member.closedAt ?? Date.now()) - removedAt
    if (admin.closedAt !== undefined)
      failures.push(`removing a member closed the admin's session (${admin.closedBy})`)
    await expectRefused(hosted, MEMBER, "a removed member signing in again", failures)
    const { NessaClient } = await import("@nessa/client")
    const late = await NessaClient.connect({
      stage: "ci",
      url: gateway.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "panel", instance: "roster-removed" },
      client: { id: "roster-removed", version: "0.1.0", platform: "node" },
      profile: "product",
      auth: { credential: before },
    }).then(
      (client) => (client.close(), "admitted"),
      (error) => refusalOf(error) ?? `failed: ${explain(error)}`,
    )
    if (late !== REFUSED)
      failures.push(`a removed member's token from before was answered ${late}`)

    await admin.client.people.restore(memberId, "member")
    const restored = await expectAdmitted(hosted, MEMBER, "a restored member", failures)
    if (!restored) return
    if (restored.client.productSession.principalId !== memberId)
      failures.push(
        `a restored member came back as ${restored.client.productSession.principalId}, not ${memberId}`,
      )
    const kept = await restored.client.conversation.read(conversationId).catch(explain)
    if (!kept?.messages?.some((each) => each.userText === said))
      failures.push("a restored member's chat lost the turn from before the removal")
    await scriptedTurn(
      restored.client,
      conversationId,
      prompt(run, STRESS.reply, step, " roster restored"),
      failures,
      "the restored member",
    )

    for (const [asked, call] of [
      ["remove themselves", () => admin.client.people.remove(adminId)],
      ["make themselves a member", () => admin.client.people.setRole(adminId, "member")],
    ]) {
      const answer = await refusalCode(call())
      if (answer !== "person_last_admin")
        failures.push(`the only admin asking to ${asked} was answered ${answer}`)
    }
    if (admin.closedAt !== undefined)
      failures.push("a refused removal of the only admin closed their session")

    await admin.client.people.setRole(memberId, "admin")
    const promoted = await waitFor(
      async () => (await refusalCode(restored.client.people.membership())) === "accepted",
      CLOSE_BOUND_MS,
    )
    if (!promoted)
      failures.push(
        `a member made an admin is still answered ${await refusalCode(restored.client.people.membership())}`,
      )

    const handedOver = await refusalCode(
      restored.client.people.setRole(adminId, "member"),
    )
    if (handedOver !== "accepted")
      failures.push(`with a second admin, demoting the first was answered ${handedOver}`)
    const alone = await refusalCode(restored.client.people.remove(memberId))
    if (alone !== "person_last_admin")
      failures.push(
        `the admin left alone asking to remove themselves was answered ${alone}`,
      )
    await restored.client.people.setRole(adminId, "admin")
    const adminAgain = await waitFor(
      async () => (await refusalCode(admin.client.people.membership())) === "accepted",
      CLOSE_BOUND_MS,
    )
    if (!adminAgain) failures.push("an admin made an admin again is still refused")

    const taken = await admin.client.people.invite(withdrawn, "member")
    await admin.client.people.withdrawInvite(taken.inviteId)
    const afterWithdrawal = await waitingInvites(admin.client)
    if (afterWithdrawal.length)
      failures.push(
        `a withdrawn invite is still listed: ${JSON.stringify(afterWithdrawal)}`,
      )
    await expectRefused(
      hosted,
      WITHDRAWN,
      "a person whose invite was withdrawn",
      failures,
    )
    if (run.stack.webDirectory && run.page)
      await windowInvites(run, hosted, admin.client, tag, failures)
    if (admin.closedAt !== undefined || restored.closedAt !== undefined)
      failures.push(
        `a session nobody removed closed (${admin.closedBy ?? restored.closedBy})`,
      )
    log(`roster sign-in: a removal closed the session in ${measured.removalClosedMs} ms`)
    if (run.evidence)
      writeFileSync(
        join(run.evidence, `roster-sign-in-r${step.index ?? 0}.json`),
        JSON.stringify(measured, null, 2),
      )
  } finally {
    await hosted.close()
  }
}
