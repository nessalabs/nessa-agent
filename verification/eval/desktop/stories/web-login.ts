import assert from "node:assert/strict"
import { request } from "node:http"
import type { BrowserContext, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { everyCredential } from "../../src/client-steps.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANE_HOME = ".workspace-pane-home"
const SESSION_LIST = ".workspace-list"

function hostRequest(
  url: string,
  path: string,
  host: string,
): Promise<number | undefined> {
  return new Promise((done, fail) => {
    const target = new URL(path, url)
    const sent = request(
      {
        host: target.hostname,
        port: target.port,
        path: target.pathname,
        headers: { host },
      },
      (answer) => {
        answer.resume()
        answer.on("end", () => done(answer.statusCode))
      },
    )
    sent.on("error", fail)
    sent.end()
  })
}

function browserPost(page: Page, path: string, body?: unknown): Promise<number> {
  return page.evaluate(
    async ({ path, body }) =>
      (
        await fetch(path, {
          method: "POST",
          headers: { "content-type": "application/json", "x-nessa-browser": "1" },
          body: body === undefined ? undefined : JSON.stringify(body),
        })
      ).status,
    { path, body },
  )
}

function sessionRows(page: Page): Promise<readonly (string | null)[]> {
  return page
    .locator(`${SESSION_LIST} [data-session-row]`)
    .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-session-row")))
}

export default story(
  {
    rule: "WEBLOGIN-001",
    scenario: "web-login-code-cookie-shared-chat-and-revoke",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const desktopPage = opened.page

    await createChatInWindow(
      desktopPage,
      client,
      agent,
      "open chat for web login check",
      "web login check ready",
      abort,
    )

    const gatewayUrl = new URL(served.url)
    assert.equal(
      await hostRequest(gatewayUrl.origin, "/", `evil.example:${gatewayUrl.port}`),
      403,
      "served window refuses requests with a foreign Host header",
    )
    assert.equal(
      await hostRequest(gatewayUrl.origin, "/", `localhost:${gatewayUrl.port}`),
      303,
      "served window redirects localhost Host to 127.0.0.1",
    )

    const browser = desktopPage.context().browser()
    assert.ok(browser, "desktop page exposes browser instance")
    const viewport = desktopPage.viewportSize()
    const userAgent = await desktopPage.evaluate(() => navigator.userAgent)

    const credentialIds = async () =>
      (await everyCredential(client)).credentials.map((each) => each.id)

    const pageErrors: string[] = []
    const signIn = async (
      context: BrowserContext,
      which: string,
      link?: string,
    ): Promise<{ readonly page: Page; readonly credentialId: string }> => {
      const before = await credentialIds()
      const minted =
        link !== undefined
          ? { code: new URL(link).hash.replace("#login=", ""), credentialId: undefined }
          : await client.organization.createCredentialLoginCode()
      const target = link ?? `${gatewayUrl.origin}/#login=${minted.code}`
      const page = await context.newPage()
      page.on("pageerror", (error) =>
        pageErrors.push(`${which} pageerror: ${error.message}`),
      )
      const response = await page.goto(target, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      const policy = response?.headers()["content-security-policy"] ?? ""
      assert.ok(
        policy.includes(`connect-src 'self' ws://${gatewayUrl.host}`),
        `${which} browser CSP includes connect-src for gateway socket`,
      )
      assert.equal(
        response?.headers()["cache-control"],
        "no-store",
        `${which} served page sets cache-control: no-store`,
      )
      await waitFor(
        () => browserPost(page, "/browser/check"),
        (status) => status === 204,
        abort,
        `${which} browser login code to establish session`,
      )
      await waitFor(
        () => page.locator(".desktop-composer").count(),
        (count) => count > 0,
        abort,
        `${which} browser window to render composer`,
      )
      const address = new URL(page.url())
      assert.equal(address.hash, "", `${which} browser stripped #login from URL`)
      assert.equal(address.search, "?gateway", `${which} browser kept ?gateway query`)

      const cookies = await context.cookies(gatewayUrl.origin)
      const cookie = cookies.find(
        (each) => each.name === `nessa-local-session-${gatewayUrl.port}`,
      )
      assert.equal(cookies.length, 1, `${which} browser holds exactly one session cookie`)
      assert.ok(cookie, `${which} browser cookie is named for the gateway port`)
      assert.equal(cookie.httpOnly, true)
      assert.equal(cookie.secure, false)
      assert.equal(cookie.sameSite, "Strict")

      assert.equal(
        await browserPost(page, "/browser/claim", { code: minted.code }),
        401,
        `${which} browser spent login code cannot be claimed twice`,
      )
      const added = (await credentialIds()).filter((id) => !before.includes(id))
      assert.equal(added.length, 1, `${which} browser sign-in minted one credential`)
      if (minted.credentialId !== undefined) {
        assert.equal(added[0], minted.credentialId)
      }
      return { page, credentialId: added[0] }
    }

    const printed = await world.server.run([
      "web",
      "link",
      "--credential-file",
      served.ownerTokenFile,
    ])
    assert.equal(printed.status, 0, `nessa web link failed: ${printed.stderr}`)
    const link = printed.stdout.trim()
    assert.match(
      link,
      new RegExp(`^${served.url}/#login=[0-9a-f]{64}$`),
      "nessa web link prints valid one-time login URL",
    )

    const contexts: BrowserContext[] = []
    try {
      const firstContext = await browser.newContext({
        viewport: viewport ?? undefined,
        userAgent,
      })
      contexts.push(firstContext)
      const first = await signIn(firstContext, "first", link)

      const promptText = `web login chat ${gatewayUrl.port}`
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["web login reply"] }, { do: "end" }],
      })
      await first.page.keyboard.press("ControlOrMeta+KeyN")
      const home = first.page.locator(`${FOCUSED_PANE} ${PANE_HOME}`)
      await waitFor(
        () => home.locator("[data-composer-field]").count(),
        (count) => count > 0,
        abort,
        "new session composer in first browser",
      )
      await home.locator("[data-composer-field]").fill(promptText)
      await home.getByRole("button", { name: "Send" }).click()

      const started = await waitFor(
        async () => {
          const { items: conversations } = await client.sessions.list()
          return (
            conversations.find(
              (each) =>
                (each.title ?? "").includes(promptText) ||
                (each.preview ?? "").includes(promptText),
            )?.sessionId ?? null
          )
        },
        (id) => id !== null,
        abort,
        "first browser message to start a gateway conversation",
      )
      assert.ok(started, "first browser started a conversation")
      assert.equal(
        await first.page.evaluate(async () => (await fetch("/output.html")).status),
        200,
        "served window serves /output.html",
      )

      const secondContext = await browser.newContext({
        viewport: viewport ?? undefined,
        userAgent,
      })
      contexts.push(secondContext)
      const second = await signIn(secondContext, "second")

      await waitFor(
        () => sessionRows(second.page),
        (rows) => rows.includes(started),
        abort,
        "chat started in first browser to appear in second browser",
      )
      await waitFor(
        () => chatRow(desktopPage, started).count(),
        (count) => count > 0,
        abort,
        "chat started in first browser to appear in desktop window",
      )

      const listed = await credentialIds()
      assert.ok(listed.includes(first.credentialId), "first credential is listed")
      assert.ok(listed.includes(second.credentialId), "second credential is listed")

      await client.organization.revokeCredential({
        credentialId: first.credentialId,
      })
      await waitFor(
        () => browserPost(first.page, "/browser/check"),
        (status) => status === 401,
        abort,
        "revoking first credential to end first browser session",
      )
      assert.equal(
        await browserPost(second.page, "/browser/check"),
        204,
        "revoking first credential leaves second browser signed in",
      )
      await client.organization.revokeCredential({
        credentialId: second.credentialId,
      })
      assert.deepEqual(pageErrors, [], "signed-in browsers logged no page errors")
    } finally {
      for (const context of contexts) {
        await context.close()
      }
    }

    assert.deepEqual(opened.errors(), [])
  },
)
