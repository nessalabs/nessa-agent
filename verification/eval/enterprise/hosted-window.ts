import assert from "node:assert/strict"
import { createServer, type Server } from "node:http"
import type { Page } from "playwright"
import hostedReturnDefaults from "../../../protocol/defaults/hosted-sign-in-return.json" with { type: "json" }
import {
  closeSettings,
  nessaClient,
  openSettings,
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
    keepFresh(connection: Pick<PersonClient["connection"], "refresh">): () => void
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
  const { HostedSignIn, connectWindow } = await nessaClient()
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

  const client = await connectWindow({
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

let nextLoopbackId = 0
const loopbacks = new Map<number, HeldLoopback>()
const installedPages = new WeakSet<Page>()

function closeAllLoopbacks(): void {
  for (const [id, held] of loopbacks) {
    loopbacks.delete(id)
    held.reject("aborted")
    held.server.closeAllConnections()
    held.server.close()
  }
}

function isCallbackRequest(url: string | undefined): boolean {
  if (!url) return false
  const expected = hostedReturnDefaults.callbackPath
  return url === expected || url.startsWith(`${expected}?`)
}

function closeLoopback(id: number, held: HeldLoopback, reason: string): Promise<void> {
  loopbacks.delete(id)
  held.reject(reason)
  held.server.closeAllConnections()
  return new Promise((resolve) => held.server.close(() => resolve()))
}

async function listenFixedPort(server: Server): Promise<void> {
  try {
    await new Promise<void>((resolve, reject) => {
      const onError = (error: NodeJS.ErrnoException) => {
        server.off("listening", onListening)
        reject(error)
      }
      const onListening = () => {
        server.off("error", onError)
        resolve()
      }
      server.once("error", onError)
      server.once("listening", onListening)
      server.listen(hostedReturnDefaults.loopbackPort, hostedReturnDefaults.loopbackHost)
    })
  } catch (error) {
    if ((error as NodeJS.ErrnoException)?.code === "EADDRINUSE")
      throw new Error(hostedReturnDefaults.errors.portInUse, { cause: error })
    throw error
  }
}

async function probeRedirectHost(url: string): Promise<{
  readonly status: number
  readonly location: string | null
  readonly contentType: string | null
  readonly body: string | null
} | null> {
  try {
    const response = await fetch(url, {
      method: "GET",
      redirect: "manual",
      signal: AbortSignal.timeout(5_000),
    })
    const body =
      response.status === 400
        ? (await response.text().catch(() => "")).slice(0, 4096)
        : (await response.body?.cancel().catch(() => {}), null)
    return {
      status: response.status,
      location: response.headers.get("location"),
      contentType: response.headers.get("content-type"),
      body,
    }
  } catch {
    return null
  }
}

async function hostedSignInHost(
  command: string,
  payload: { readonly id?: number; readonly url?: string } = {},
): Promise<
  | { readonly id: number; readonly port: number }
  | {
      readonly status: number
      readonly location: string | null
      readonly contentType: string | null
      readonly body: string | null
    }
  | string
  | null
> {
  if (command === "hosted_sign_in_probe_redirect") {
    return typeof payload.url === "string" ? probeRedirectHost(payload.url) : null
  }
  if (command === "hosted_sign_in_listen") {
    for (const [priorId, prior] of [...loopbacks.entries()]) {
      await closeLoopback(priorId, prior, hostedReturnDefaults.errors.cancelled)
    }
    let resolveAnswer!: (value: string) => void
    let rejectAnswer!: (reason: unknown) => void
    const answered = new Promise<string>((resolve, reject) => {
      resolveAnswer = resolve
      rejectAnswer = reject
    })
    answered.catch(() => {})
    const server = createServer((request, response) => {
      if (request.method !== "GET" || !isCallbackRequest(request.url)) {
        response.writeHead(404).end()
        return
      }
      response
        .writeHead(200, { "content-type": "text/html; charset=utf-8" })
        .end("<p>You are signed in. You can close this tab and go back to Nessa.</p>")
      const address = server.address()
      const port = typeof address === "object" && address !== null ? address.port : 0
      resolveAnswer(`http://${hostedReturnDefaults.loopbackHost}:${port}${request.url}`)
    })
    await listenFixedPort(server)
    const address = server.address()
    if (typeof address !== "object" || address === null) {
      server.close()
      throw new Error("loopback return server got no port")
    }
    nextLoopbackId += 1
    const id = nextLoopbackId
    loopbacks.set(id, {
      server,
      answered,
      resolve: resolveAnswer,
      reject: rejectAnswer,
    })
    return { id, port: address.port }
  }

  const id = payload.id
  const held = id === undefined ? undefined : loopbacks.get(id)
  if (command === "hosted_sign_in_cancel") {
    if (held && id !== undefined)
      await closeLoopback(id, held, hostedReturnDefaults.errors.cancelled)
    return ""
  }
  if (!held) throw new Error(hostedReturnDefaults.errors.notListening)
  try {
    return await held.answered
  } finally {
    if (id !== undefined) loopbacks.delete(id)
    held.server.closeAllConnections()
    held.server.close()
  }
}

export async function joinTeamFromSettings(
  page: Page,
  gatewayUrl: string,
  idp: HostedIdentityProvider,
  user: string,
  abort: AbortSignal,
): Promise<void> {
  await openSettings(page, abort, "People")
  await page.locator("[data-join-organization]").click({ timeout: UI_TIMEOUT_MS })
  await completeAddOrganizationSignIn(page, gatewayUrl, idp, user, abort)
  await page
    .locator('[data-devices-page="add-organization"]')
    .waitFor({ state: "detached", timeout: UI_TIMEOUT_MS })
  await closeSettings(page, abort)
}

export async function completeAddOrganizationSignIn(
  page: Page,
  gatewayUrl: string,
  idp: HostedIdentityProvider,
  user: string,
  abort: AbortSignal,
): Promise<void> {
  if (!installedPages.has(page)) {
    await page.exposeFunction("__fakeHostedSignIn", hostedSignInHost)
    installedPages.add(page)
  }
  idp.signInAs(user)

  try {
    await page.locator("[data-organization-address]").fill(gatewayUrl)
    await page.locator('[data-organization-action="check"]').click()

    const signIn = page.locator('[data-organization-action="sign-in"]')
    try {
      await signIn.waitFor({ timeout: 15_000 })
    } catch (error) {
      const step = await page
        .locator('[data-devices-page="add-organization"]')
        .getAttribute("data-organization-step")
        .catch(() => null)
      const message = await page
        .locator("[data-organization-message]")
        .textContent()
        .catch(() => null)
      throw new Error(
        `sign-in action did not appear (step=${String(step)}, message=${String(message)})`,
        { cause: error },
      )
    }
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
  } finally {
    closeAllLoopbacks()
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
  idp.member(user)
  await waitForDirectorySync(idp, realTimer())

  await openDevicesView(page, abort)
  await page.locator('[data-devices-action="add"]').click({ timeout: 15_000 })
  await page.locator('[data-devices-add="organization"]').waitFor({ timeout: 15_000 })
  await page.locator('[data-devices-add="organization"]').click()

  await completeAddOrganizationSignIn(page, gatewayUrl, idp, user, abort)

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
