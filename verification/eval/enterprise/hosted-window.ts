import assert from "node:assert/strict"
import { createServer, type Server } from "node:http"
import type { Page } from "playwright"
import {
  closeSettings,
  nessaClient,
  openSettingsTab,
  waitFor,
  waitForDirectorySync,
  type HostedIdentityProvider,
  type PersonClient,
} from "../src/index.ts"
import { realTimer } from "../src/time.ts"

const CALLBACK = "http://127.0.0.1:9/callback"
const UI_TIMEOUT_MS = 30_000

export type HostedSession = {
  readonly client: PersonClient
  readonly signIn: {
    tokens(): Promise<
      | {
          readonly token: string
          readonly expiresAt: number
          readonly refreshToken?: string
        }
      | undefined
    >
    refresh(): Promise<{ readonly token: string; readonly expiresAt: number }>
    keepFresh(auth: PersonClient["auth"]): () => void
    credentialSource(): {
      load(target: {
        readonly clientId: string
        readonly stage: string
        readonly url: string
      }): Promise<unknown>
    }
  }
  closedBy?: string
  closeCode?: number
  closedAt?: number
}

export async function signInHostedSession(
  gatewayUrl: string,
  user: string,
  wallNow: () => number,
  instancePrefix: string,
): Promise<HostedSession> {
  const { HostedSignIn, NessaClient } = await nessaClient()
  const signIn = await HostedSignIn.forGateway(gatewayUrl, { now: wallNow })
  assert.ok(signIn, "hosted gateway describes hosted sign-in")
  const pending = await signIn.begin(CALLBACK)
  const authorize = new URL(pending.url)
  authorize.searchParams.set("login_hint", user)
  const approved = await fetch(authorize, { redirect: "manual" })
  const location = approved.headers.get("location")
  assert.equal(approved.status, 302)
  assert.ok(location)
  await pending.complete(location)
  const tokens = await signIn.tokens()
  assert.ok(tokens?.token, `hosted sign-in issued token for ${user}`)

  const client = await NessaClient.connect({
    stage: "ci",
    url: gatewayUrl.replace(/^http/, "ws"),
    role: "surface",
    surface: { kind: "panel", instance: `${instancePrefix}-${user}` },
    client: {
      id: `${instancePrefix}-${user}`,
      version: "0.1.0",
      platform: "node",
    },
    profile: "product",
    credentialSource: signIn.credentialSource(),
  })
  const session: HostedSession = { client, signIn }
  client.onConnectionStateChange((state) => {
    if (state.status === "closed" && session.closedAt === undefined) {
      session.closedAt = wallNow()
      const err = state.error as
        | {
            readonly closeReason?: string
            readonly closeCode?: number
            readonly code?: number
          }
        | undefined
      session.closedBy = err?.closeReason ?? state.error?.message
      session.closeCode = err?.closeCode ?? err?.code
    }
  })
  return session
}

export async function openDevicesView(page: Page, abort: AbortSignal): Promise<void> {
  if ((await page.locator("#settings-panel").count()) > 0)
    await closeSettings(page, abort).catch(() => {})
  const sidebar = await page.evaluate(
    () =>
      (document.querySelector("[data-workspace]") as HTMLElement | null)?.dataset.sidebar,
  )
  if (sidebar !== "open") await page.keyboard.press("ControlOrMeta+KeyB")
  const mark = page.locator(".sidebar-view-toggle").first()
  if ((await mark.count()) > 0 && (await mark.getAttribute("data-view")) !== "places")
    await mark.click()
  await page.locator(".sidebar-place", { hasText: "Devices" }).click()
  await page.locator('[data-cover="place-view"]').waitFor({ timeout: 5_000 })
  await page.locator('[data-devices-action="add"]').waitFor({ timeout: 15_000 })
}

export async function showTasksView(page: Page): Promise<void> {
  const mark = page.locator(".sidebar-view-toggle").first()
  if ((await mark.count()) > 0 && (await mark.getAttribute("data-view")) === "places") {
    await mark.click()
    await page
      .locator('[data-cover="place-view"]')
      .waitFor({ state: "detached", timeout: 5_000 })
  }
}

type HeldLoopback = {
  readonly server: Server
  readonly answered: Promise<string>
  readonly resolve: (value: string) => void
  readonly reject: (reason: unknown) => void
}

const loopbacks = new Map<number, HeldLoopback>()
const installedPages = new WeakSet<Page>()

function closeAllLoopbacks(): void {
  for (const [port, held] of loopbacks) {
    loopbacks.delete(port)
    held.reject("aborted")
    held.server.closeAllConnections()
    held.server.close()
  }
}

async function hostedSignInHost(
  command: string,
  payload: { readonly port?: number } = {},
): Promise<number | string> {
  if (command === "hosted_sign_in_listen") {
    let resolveAnswer!: (value: string) => void
    let rejectAnswer!: (reason: unknown) => void
    const answered = new Promise<string>((resolve, reject) => {
      resolveAnswer = resolve
      rejectAnswer = reject
    })
    answered.catch(() => {})
    const server = createServer((request, response) => {
      if (request.method !== "GET" || !(request.url ?? "").startsWith("/callback")) {
        response.writeHead(404).end()
        return
      }
      response
        .writeHead(200, { "content-type": "text/html; charset=utf-8" })
        .end("<p>You are signed in. You can close this tab and go back to Nessa.</p>")
      const address = server.address()
      const port = typeof address === "object" && address !== null ? address.port : 0
      resolveAnswer(`http://127.0.0.1:${port}${request.url}`)
    })
    await new Promise<void>((resolve, reject) => {
      server.once("error", reject)
      server.listen(0, "127.0.0.1", () => resolve())
    })
    const address = server.address()
    if (typeof address !== "object" || address === null) {
      server.close()
      throw new Error("loopback return server got no port")
    }
    loopbacks.set(address.port, {
      server,
      answered,
      resolve: resolveAnswer,
      reject: rejectAnswer,
    })
    return address.port
  }

  const port = payload.port
  const held = port === undefined ? undefined : loopbacks.get(port)
  if (!held) throw new Error("not-listening")
  if (command === "hosted_sign_in_cancel") held.reject("cancelled")
  try {
    return await held.answered
  } finally {
    if (port !== undefined) loopbacks.delete(port)
    held.server.closeAllConnections()
    held.server.close()
  }
}

export async function desktopSignInToOrg(
  page: Page,
  gatewayUrl: string,
  idp: HostedIdentityProvider,
  options: { readonly user?: string; readonly keep?: boolean },
  abort: AbortSignal,
): Promise<void> {
  const user = options.user ?? "user_desktop"
  const keep = options.keep ?? false
  if (!installedPages.has(page)) {
    await page.exposeFunction("__fakeHostedSignIn", hostedSignInHost)
    installedPages.add(page)
  }
  idp.member(user)
  await waitForDirectorySync(idp, realTimer())
  idp.signInAs(user)

  try {
    await openDevicesView(page, abort)
    await page.locator('[data-devices-action="add"]').click({ timeout: 15_000 })
    await page.locator('[data-devices-add="organization"]').waitFor({ timeout: 15_000 })
    await page.locator('[data-devices-add="organization"]').click()
    await page.locator("[data-organization-address]").fill(gatewayUrl)
    await page.getByRole("button", { name: "Continue", exact: true }).click()

    const signIn = page.locator('[data-organization-action="sign-in"]')
    await signIn.waitFor({ timeout: 15_000 })
    const label = (await signIn.textContent()) ?? ""
    assert.ok(
      label.includes(new URL(idp.issuer).host),
      `organization sign-in names ${label}`,
    )

    await page.evaluate((base) => {
      const win = window as unknown as {
        __hostedHanded: string | null
        __hostedClick: typeof HTMLAnchorElement.prototype.click
      }
      win.__hostedHanded = null
      win.__hostedClick = HTMLAnchorElement.prototype.click
      HTMLAnchorElement.prototype.click = function (this: HTMLAnchorElement) {
        if (this.href.startsWith(base)) win.__hostedHanded = this.href
        else win.__hostedClick.call(this)
      }
    }, idp.issuer)

    let address: string
    try {
      await signIn.click()
      const found = await waitFor(
        async () =>
          page.evaluate(
            () => (window as unknown as { __hostedHanded: string | null }).__hostedHanded,
          ),
        (value) => typeof value === "string" && value.length > 0,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        "organization sign-in to open browser URL",
      )
      assert.ok(found, "organization sign-in handed an authorize URL")
      address = found
    } finally {
      await page
        .evaluate(() => {
          const win = window as unknown as {
            __hostedClick?: typeof HTMLAnchorElement.prototype.click
          }
          if (win.__hostedClick) HTMLAnchorElement.prototype.click = win.__hostedClick
        })
        .catch(() => {})
    }

    const returnPage = await page.context().newPage()
    try {
      await returnPage.goto(address, { waitUntil: "domcontentloaded" }).catch(() => {})
      await returnPage.waitForLoadState("domcontentloaded").catch(() => {})
      await waitFor(
        async () =>
          ((await returnPage.textContent("body").catch(() => "")) ?? "").includes(
            "You are signed in",
          ),
        (shown) => shown,
        AbortSignal.any([abort, AbortSignal.timeout(20_000)]),
        "loopback return page to confirm sign-in",
      )
      assert.equal(
        new URL(returnPage.url()).searchParams.has("id_token"),
        false,
        "provider redirect does not carry id_token in URL",
      )
    } finally {
      await returnPage.close().catch(() => {})
    }

    await waitFor(
      async () =>
        (await page.locator('[data-devices-page="add-organization"]').count()) === 0,
      (done) => done,
      AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "organization add flow to close",
    )

    await openSettingsTab(page, abort, "Connections", "Gateways")
    const row = page.locator(
      `[data-gateway-url^="ws://127.0.0.1:${new URL(gatewayUrl).port}"]`,
    )
    await waitFor(
      async () =>
        (await row.count()) > 0 &&
        (await row.getAttribute("data-gateway-status")) === "connected",
      (connected) => connected,
      AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "organization gateway to show connected in Settings > Gateways",
    )

    if (keep) {
      await closeSettings(page, abort)
      return
    }
    const remove = row.getByRole("button", { name: "Remove" })
    if ((await remove.count()) > 0) await remove.click().catch(() => {})
    await closeSettings(page, abort)
    await showTasksView(page)
  } finally {
    closeAllLoopbacks()
  }
}

export async function forgetOrganizationGateway(
  page: Page,
  gatewayUrl: string,
  abort: AbortSignal,
): Promise<void> {
  const port = new URL(gatewayUrl).port
  await openSettingsTab(page, abort, "Connections", "Gateways").catch(() => {})
  const row = page.locator(`[data-gateway-url^="ws://127.0.0.1:${port}"]`)
  const remove = row.getByRole("button", { name: "Remove" })
  if ((await remove.count()) > 0) await remove.click().catch(() => {})
  await closeSettings(page, abort).catch(() => {})
  await showTasksView(page).catch(() => {})
}
