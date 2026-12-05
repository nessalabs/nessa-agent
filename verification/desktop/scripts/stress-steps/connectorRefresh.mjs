import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"

export const plan = {
  knob: "connectorRefresh",
  default: 1,
  needs: ["teamOAuth"],
  what: "a team connector's consent is kept only after the admin who opened its one-time link confirms the account in that browser: a callback finished in another browser ends the attempt and stores nothing, a foreign account shown on the confirm page is cancelled and stores nothing, a link preview of the start page binds nothing, a Continue posted from another site is refused, the start link opens once on Continue, every consent URL asks for a prompt and carries PKCE, the confirmed connector lists ready at generation 1, and revoke deletes it and tells the provider",
  after: 310,
}

const expect = (failures, got, want, what) => {
  if (got !== want) failures.push(`${what}: ${got}, not ${want}`)
}

class Browser {
  cookies = new Map()

  async get(url, { method = "GET", body, origin } = {}) {
    const headers = {}
    if (method === "POST") headers.origin = origin ?? new URL(url).origin
    if (this.cookies.size)
      headers.cookie = [...this.cookies]
        .map(([name, value]) => `${name}=${value}`)
        .join("; ")
    if (body) headers["content-type"] = "application/x-www-form-urlencoded"
    const answer = await fetch(url, { method, body, headers, redirect: "manual" })
    for (const line of answer.headers.getSetCookie?.() ?? []) {
      const [pair, ...attributes] = line.split(";")
      const [name, value] = pair.split("=")
      if (attributes.some((each) => each.trim().toLowerCase() === "max-age=0"))
        this.cookies.delete(name.trim())
      else this.cookies.set(name.trim(), value)
    }
    return {
      status: answer.status,
      location: answer.headers.get("location"),
      text: await answer.text(),
    }
  }
}

const field = (html, name) => new RegExp(`name=${name} value="([^"]+)"`).exec(html)?.[1]

export default async function connectorRefreshStep(run, step, failures) {
  const provider = run.stack.fixtures.teamOAuth
  const group = await groupWithPeople(run, step, "cr")
  const admin = group.admin
  let connectorId
  const status = async () => {
    const { connectors } = await admin.team.connectors(group.groupId)
    const listed = connectors.find((each) => each.connectorId === connectorId)
    return listed ? `${listed.status}:${listed.generation ?? "-"}` : "missing"
  }
  const revision = async () => (await admin.team.connectors()).revision
  const open = async (account, browser) => {
    const authorized = await admin.team.authorizeConnector(await revision(), connectorId)
    if (authorized.status !== "pending_consent") {
      failures.push(`authorize answered ${authorized.status}, not pending_consent`)
      return null
    }
    const preview = await new Browser().get(authorized.consentUrl)
    expect(failures, preview.status, 200, "the start page before Continue")
    const forged = await new Browser().get(authorized.consentUrl, {
      method: "POST",
      body: "action=confirm",
      origin: "https://elsewhere.test",
    })
    expect(failures, forged.status, 403, "a Continue posted from another site")
    const started = await browser.get(authorized.consentUrl, {
      method: "POST",
      body: "action=confirm",
    })
    if (started.status !== 303 || !started.location) {
      failures.push(`the start link answered ${started.status}`)
      return null
    }
    const again = await new Browser().get(authorized.consentUrl, {
      method: "POST",
      body: "action=confirm",
    })
    expect(failures, again.status, 404, "the start link opened a second time")
    const consent = new URL(started.location)
    expect(
      failures,
      consent.searchParams.get("prompt"),
      "consent",
      "the consent URL's prompt",
    )
    expect(
      failures,
      consent.searchParams.get("code_challenge_method"),
      "S256",
      "the consent URL's PKCE method",
    )
    expect(
      failures,
      consent.searchParams.get("state"),
      `local.${authorized.attemptId}`,
      "the consent URL's state",
    )
    provider.consentAs(account)
    const callback = provider.approve(started.location)
    return { callback, attemptId: authorized.attemptId }
  }
  try {
    const created = await admin.team.createConnector(await revision(), {
      ownerId: group.groupId,
      kind: "remote_mcp",
      name: `stress-cr${step.index}-s${run.knobs.seed}`,
      url: provider.resource,
    })
    connectorId = created.connectorId
    expect(failures, await status(), "needs_consent:-", "a new connector")

    const opener = new Browser()
    const lured = await open("victim@example.test", opener)
    if (!lured) return
    const delivered = await new Browser().get(lured.callback)
    expect(failures, delivered.status, 303, "the callback from another browser")
    const elsewhere = await new Browser().get(delivered.location)
    expect(failures, elsewhere.status, 403, "the confirm page in another browser")
    const late = await opener.get(delivered.location)
    expect(failures, late.status, 404, "the confirm page after another browser ended it")
    const replay = await opener.get(lured.callback)
    expect(failures, replay.status, 404, "a second callback for an ended attempt")
    expect(
      failures,
      await status(),
      "needs_consent:-",
      "after a callback in another browser",
    )

    const admins = new Browser()
    const injected = await open("mallory@other.test", admins)
    if (!injected) return
    const shown = await admins.get((await admins.get(injected.callback)).location)
    expect(failures, shown.status, 200, "the confirm page for an injected account")
    if (!shown.text.includes("mallory@other.test"))
      failures.push("the confirm page did not show the account the provider returned")
    const cancelled = await admins.get(
      new URL("/oauth/confirm", injected.callback).toString(),
      {
        method: "POST",
        body: new URLSearchParams({
          attempt: field(shown.text, "attempt") ?? "",
          confirm: field(shown.text, "confirm") ?? "",
          action: "cancel",
        }).toString(),
      },
    )
    expect(failures, cancelled.status, 200, "cancelling the injected account")
    expect(failures, await status(), "needs_consent:-", "after a cancelled account")

    const browser = new Browser()
    const good = await open("admin@team.test", browser)
    if (!good) return
    const page = await browser.get((await browser.get(good.callback)).location)
    expect(failures, page.status, 200, "the confirm page")
    if (!page.text.includes("admin@team.test"))
      failures.push("the confirm page did not show the admin's account")
    const confirmed = await browser.get(
      new URL("/oauth/confirm", good.callback).toString(),
      {
        method: "POST",
        body: new URLSearchParams({
          attempt: field(page.text, "attempt") ?? "",
          confirm: field(page.text, "confirm") ?? "",
          action: "confirm",
        }).toString(),
      },
    )
    expect(failures, confirmed.status, 200, "confirming the admin's account")
    expect(failures, await status(), "ready:1", "after the admin confirmed")
    const exchanges = provider.codes()
    if (!exchanges.length) failures.push("the provider saw no code exchange")
    const revoked = await admin.team.revokeConnector(await revision(), connectorId)
    expect(failures, revoked.applied, true, "revoking the connector")
    expect(failures, await status(), "needs_consent:-", "after revoke")
    if (!provider.revocations().length) failures.push("revoke did not tell the provider")
    expect(
      failures,
      await refusal(admin.team.authorizeConnector((await revision()) + 1, connectorId)),
      "revision_conflict",
      "authorize at a stale revision",
    )
  } finally {
    if (connectorId)
      await admin.team
        .removeConnector(await revision(), connectorId)
        .catch((error) =>
          failures.push(`removing the connector: ${error?.message ?? error}`),
        )
    await group.close()
  }
}
