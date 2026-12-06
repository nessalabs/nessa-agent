import { readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { CannotRun } from "../lib/cli.mjs"
import { FormBrowser } from "../lib/form-browser.mjs"
import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"

export const plan = {
  knob: "teamGithubApps",
  default: 1,
  needs: ["modelProvider"],
  make: (knobs) =>
    Array.from({ length: knobs.teamGithubApps }, (_, slot) => ({
      kind: "teamGithubApp",
      slot,
    })),
  what: "the organization's GitHub App is registered through GitHub's manifest flow only by the admin who opened the one-time link and confirmed the App's owner in that browser: a member may not start it, a link preview and a Continue posted from another site bind nothing, a callback from another browser ends the attempt before its code is converted, a cancelled confirm stores nothing, the confirm page asked for from another browser ends the attempt, the good path runs in a real browser and stores the App once (a second register answers registered); a github_app connector is made only for an installation of that App, read with a JWT GitHub verifies against the App's key, and only after the caller may make it (a member is refused before GitHub is asked; an unknown installation and a GitHub outage are refused and make nothing, and a retried create is answered from what was made even while GitHub is down), and the connector attaches to a team profile",
  after: 314,
}

const OWNER = "stress-org"

const expect = (failures, got, want, what) => {
  if (got !== want) failures.push(`teamGithubApp: ${what}: ${got}, not ${want}`)
}

const unescaped = (text) =>
  text
    .replaceAll("&quot;", '"')
    .replaceAll("&#39;", "'")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&")

const formOf = (html) => {
  const action = /<form method=post action="([^"]+)"/.exec(html)?.[1]
  const fields = new URLSearchParams()
  for (const [, name, value] of html.matchAll(
    /<input type=hidden name=(\w+) value="([^"]*)">/g,
  ))
    fields.set(name, unescaped(value))
  return action ? { action: unescaped(action), fields } : null
}

const registrationAudit = (run) => {
  const root = run.stack.gateway.directory
  const file = readdirSync(root, { recursive: true }).find((name) =>
    String(name).endsWith("connector-audit.jsonl"),
  )
  if (!file) return []
  return readFileSync(join(root, String(file)), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line))
    .filter((record) => record.action === "github_app.register")
}

/** Through GitHub's pages as `browser`, up to the callback GitHub sends back. */
async function createOnGithub(browser, startUrl, failures) {
  const started = await browser.get(startUrl, { method: "POST", body: "action=confirm" })
  expect(failures, started.status, 200, "Continue on the start page")
  const manifest = formOf(started.text)
  if (!manifest) {
    failures.push("teamGithubApp: the start page posted no manifest form")
    return null
  }
  manifest.fields.set("action", "confirm")
  const github = await browser.get(manifest.action, {
    method: "POST",
    body: manifest.fields.toString(),
  })
  expect(failures, github.status, 200, "GitHub's create page")
  const create = formOf(github.text)
  if (!create) return null
  const created = await browser.get(new URL(create.action, manifest.action).toString(), {
    method: "POST",
    body: create.fields.toString(),
  })
  expect(failures, created.status, 302, "Create on GitHub")
  return created.location
}

export default async function teamGithubAppStep(run, step, failures) {
  const github = run.stack.github
  if (!github) throw new CannotRun("the stack runs no fake GitHub")
  const group = await groupWithPeople(run, step, "gh")
  const admin = group.admin
  const made = []
  try {
    const member = group.people[0].client
    const forbidden = await refusal(member.team.registerGithubApp())
    if (forbidden === "allowed")
      failures.push("teamGithubApp: a member started the App's registration")
    const before = await admin.team.githubApp()
    if (before.registered && !step.slot)
      failures.push("teamGithubApp: the App was registered before the first step")
    if (!before.registered) {
      const conversions = github.appCalls.conversions

      const lured = await admin.team.registerGithubApp()
      expect(failures, lured.status, "pending", "register with no App")
      const preview = await new FormBrowser().get(lured.startUrl)
      expect(failures, preview.status, 200, "a link preview of the start page")
      const forged = await new FormBrowser().get(lured.startUrl, {
        method: "POST",
        body: "action=confirm",
        origin: "https://elsewhere.test",
      })
      expect(failures, forged.status, 403, "a Continue posted from another site")
      const opener = new FormBrowser()
      const callback = await createOnGithub(opener, lured.startUrl, failures)
      if (!callback) return
      const again = await new FormBrowser().get(lured.startUrl, {
        method: "POST",
        body: "action=confirm",
      })
      expect(failures, again.status, 404, "the start link opened a second time")
      expect(
        failures,
        (await new FormBrowser().get(callback)).status,
        403,
        "the callback in another browser",
      )
      expect(
        failures,
        github.appCalls.conversions,
        conversions,
        "conversions after a callback in another browser",
      )
      expect(
        failures,
        (await opener.get(callback)).status,
        404,
        "the opener's callback after another browser ended it",
      )

      const peeked = await admin.team.registerGithubApp()
      const peeker = new FormBrowser()
      const peekBack = await createOnGithub(peeker, peeked.startUrl, failures)
      if (!peekBack) return
      const peekDelivered = await peeker.get(peekBack)
      expect(failures, peekDelivered.status, 303, "the callback before a peek")
      const peekConfirm = new URL(peekDelivered.location, peekBack).toString()
      expect(
        failures,
        (await new FormBrowser().get(peekConfirm)).status,
        404,
        "the confirm page in another browser",
      )
      expect(
        failures,
        (await peeker.get(peekConfirm)).status,
        404,
        "the opener's confirm page after another browser asked for it",
      )

      const declined = await admin.team.registerGithubApp()
      const browser = new FormBrowser()
      const back = await createOnGithub(browser, declined.startUrl, failures)
      if (!back) return
      const delivered = await browser.get(back)
      expect(failures, delivered.status, 303, "the callback in the opener's browser")
      const shown = await browser.get(new URL(delivered.location, back).toString())
      expect(failures, shown.status, 200, "the confirm page")
      const app = github.lastApp()
      if (!shown.text.includes(app.slug) || !shown.text.includes(app.owner))
        failures.push(
          "teamGithubApp: the confirm page did not name the App and its owner",
        )
      const confirm = formOf(shown.text)
      confirm.fields.set("action", "cancel")
      const cancelled = await browser.get(new URL(confirm.action, back).toString(), {
        method: "POST",
        body: confirm.fields.toString(),
      })
      expect(failures, cancelled.status, 200, "Cancel on the confirm page")
      expect(failures, (await admin.team.githubApp()).registered, false, "after Cancel")

      const kept = await admin.team.registerGithubApp(OWNER)
      const context = await run.page.context().browser().newContext()
      try {
        const tab = await context.newPage()
        expect(
          failures,
          (await tab.goto(kept.startUrl))?.status(),
          200,
          "the start page in a real browser",
        )
        await tab.getByRole("button", { name: "Continue" }).click()
        await tab.getByRole("button", { name: "Create the App on GitHub" }).click()
        await tab.getByRole("button", { name: "Create GitHub App" }).click()
        await tab.waitForURL((url) => url.pathname === "/github-app/confirm", {
          timeout: 15_000,
        })
        if (!(await tab.content()).includes(OWNER))
          failures.push(`teamGithubApp: the confirm page did not name ${OWNER}`)
        await tab.getByRole("button", { name: "Use this App" }).click()
        const done = await tab
          .locator("h1", { hasText: "GitHub App registered" })
          .waitFor({ timeout: 15_000 })
          .then(() => "GitHub App registered")
          .catch(async () => tab.locator("h1").textContent())
        expect(failures, done, "GitHub App registered", "confirming in a real browser")
      } finally {
        await context.close()
      }
      const registered = github.lastApp()
      const audited = registrationAudit(run)
        .filter((record) => record.generation === registered.id)
        .map((record) => `${record.intent ? "intent" : "outcome"}:${record.outcome}`)
      expect(
        failures,
        audited.join(","),
        "intent:register,outcome:registered",
        "the registration's audit records",
      )
      if (
        !registrationAudit(run).some(
          (record) =>
            record.outcome === "cancelled" && record.initiator.startsWith("principal:"),
        )
      )
        failures.push(
          "teamGithubApp: the cancelled registration was not audited with its admin",
        )
      expect(
        failures,
        new URL(registered.manifest.redirect_url).pathname,
        "/github-app/callback",
        "the manifest's redirect_url",
      )
      expect(failures, registered.manifest.public, false, "the manifest's public")
      const read = await admin.team.githubApp()
      expect(failures, read.registered, true, "githubApp.read after confirming")
      expect(failures, read.appId, registered.id, "the registered App id")
      expect(failures, read.owner, OWNER, "the registered App's owner")
      expect(
        failures,
        read.installUrl,
        new URL(
          `/apps/${registered.slug}/installations/new`,
          github.installUrl,
        ).toString(),
        "the install link",
      )
    }
    expect(
      failures,
      (await admin.team.registerGithubApp()).status,
      "registered",
      "register with an App",
    )

    const revision = async () => (await admin.team.connectors()).revision
    const create = async (name, installationId) =>
      admin.team.createConnector(await revision(), {
        ownerId: group.groupId,
        kind: "github_app",
        name: `stress-gh${step.index}-s${run.knobs.seed}-${name}`,
        installationId,
      })
    const installationReads = github.appCalls.installation
    const memberMade = await refusal(
      member.team.createConnector(await revision(), {
        ownerId: group.groupId,
        kind: "github_app",
        name: `stress-gh${step.index}-s${run.knobs.seed}-member`,
        installationId: 999_998,
      }),
    )
    if (memberMade === "allowed")
      failures.push("teamGithubApp: a member made a github_app connector")
    expect(
      failures,
      github.appCalls.installation,
      installationReads,
      "GitHub installation reads for a member's refused connector",
    )
    expect(
      failures,
      await refusal(create("unknown", 999_999)),
      "github_installation_unknown",
      "a connector for an installation GitHub does not have",
    )
    const installation = github.install(OWNER)
    github.appOutage(true)
    try {
      expect(
        failures,
        await refusal(create("outage", installation)),
        "github_app_unavailable",
        "a connector while GitHub is down",
      )
    } finally {
      github.appOutage(false)
    }
    const refusedJwts = github.appCalls.refused
    const once = {
      requestId: `stress-gh${step.index}-s${run.knobs.seed}-repos`,
      revision: await revision(),
      ownerId: group.groupId,
      kind: "github_app",
      name: `stress-gh${step.index}-s${run.knobs.seed}-repos`,
      installationId: installation,
    }
    const connector = await admin.wire.request("connector.create", once)
    made.push(connector.connectorId)
    expect(failures, github.appCalls.refused, refusedJwts, "JWTs GitHub refused")
    github.appOutage(true)
    try {
      const retried = await admin.wire
        .request("connector.create", once)
        .catch((error) => ({
          error: error.code ?? error.message,
        }))
      expect(
        failures,
        `${retried.connectorId}:${retried.applied}`,
        `${connector.connectorId}:false`,
        "a retried create while GitHub is down",
      )
    } finally {
      github.appOutage(false)
    }
    const { connectors } = await admin.team.connectors(group.groupId)
    const listed = connectors.filter((each) => each.kind === "github_app")
    expect(failures, listed.length, 1, "github_app connectors of the team")
    expect(failures, listed[0]?.installationId, installation, "the listed installation")
    const profileId = await group.profile()
    const { revision: profiles } = await admin.team.profiles(group.groupId)
    await admin.team.attachConnector(profiles, profileId, connector.connectorId)
    const attached = (await admin.team.profiles(group.groupId)).profiles.find(
      (each) => each.profileId === profileId,
    )
    if (!attached?.connectorIds?.includes(connector.connectorId))
      failures.push("teamGithubApp: the profile does not attach the github_app connector")
    await admin.team.detachConnector(
      (await admin.team.profiles(group.groupId)).revision,
      profileId,
      connector.connectorId,
    )
  } finally {
    for (const connectorId of made)
      await admin.team
        .removeConnector(
          await admin.team.connectors().then((each) => each.revision),
          connectorId,
        )
        .catch(() => {})
    await group.close()
  }
}
