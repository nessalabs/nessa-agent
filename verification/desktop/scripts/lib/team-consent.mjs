/**
 * A team connector's consent, given the way an admin gives it: its one-time
 * link opened in a real browser, Continue, the provider's sign-in as
 * `account`, and that account confirmed on the gateway's page. Says whether
 * every page came as it should; each one that did not is a failure.
 */
export async function consentInBrowser(run, admin, connectorId, account, failures) {
  const provider = run.stack.fixtures.teamOAuth
  const expect = (got, want, what) => {
    if (got !== want) failures.push(`${what}: ${got}, not ${want}`)
  }
  const { revision } = await admin.team.connectors()
  const authorized = await admin.team.authorizeConnector(revision, connectorId)
  if (authorized.status !== "pending_consent") {
    failures.push(`authorize answered ${authorized.status}, not pending_consent`)
    return false
  }
  provider.consentAs(account)
  const context = await run.page
    .context()
    .browser()
    .newContext({ ignoreHTTPSErrors: true })
  try {
    const tab = await context.newPage()
    const start = await tab.goto(authorized.consentUrl)
    expect(start?.status(), 200, "the start page in a real browser")
    await tab.getByRole("button", { name: "Continue to sign in" }).click()
    await tab.waitForURL((url) => url.pathname === "/oauth/confirm", {
      timeout: 15_000,
    })
    const heading = await tab
      .locator("h1", { hasText: "Confirm the account" })
      .waitFor({ timeout: 15_000 })
      .then(() => "Confirm the account")
      .catch(async () => tab.locator("h1").textContent())
    expect(heading, "Confirm the account", "the confirm page in a real browser")
    if (!(await tab.content()).includes(account))
      failures.push(`the confirm page did not show ${account}`)
    await tab.getByRole("button", { name: "Use this account" }).click()
    const done = await tab
      .locator("h1", { hasText: "Connected" })
      .waitFor({ timeout: 15_000 })
      .then(() => "Connected")
      .catch(async () => tab.locator("h1").textContent())
    expect(done, "Connected", `confirming ${account} in a real browser`)
    return done === "Connected"
  } finally {
    await context.close()
  }
}
