import { resolve } from "node:path"
import type { Page, Route } from "playwright"
import desktopApp from "../../../src-tauri/tauri.conf.json" with { type: "json" }
import panelApp from "../../../src-tauri/panel/tauri.conf.json" with { type: "json" }
import zoom from "../../../src/host/window-zoom.json" with { type: "json" }
import type { AppFolderPick, DesktopHost, HostAsks } from "./api.ts"
import { repoRoot } from "./capabilities.ts"
import { gatewayHost } from "./desktop-host.mjs"

export const HOST_PAGE = "/desktop.html"

const SANDBOX_PROXY = "http://nessa-sandbox.localhost/proxy.html"

export async function serveAppSandbox(page: Page): Promise<void> {
  await page.route(SANDBOX_PROXY, (route) =>
    route.fulfill({
      contentType: "text/html; charset=utf-8",
      path: resolve(repoRoot, "src/desktop/widgets/app/sandbox/proxy.html"),
    }),
  )
  await page.addInitScript((url) => {
    if (window.top !== window) return
    document.addEventListener("readystatechange", () => {
      if (document.querySelector('meta[name="nessa-app-sandbox"]')) return
      const meta = document.createElement("meta")
      meta.name = "nessa-app-sandbox"
      meta.content = url
      document.head.append(meta)
    })
  }, SANDBOX_PROXY)
}

function framesAllowedBy(page: string): string {
  const { csp } = (page === HOST_PAGE ? desktopApp : panelApp).app.security
  const frames = csp.split(";").find((each) => each.trim().startsWith("frame-src "))
  if (!frames) throw new Error(`the desktop app's policy for ${page} allows no frame`)
  return frames.trim()
}

async function serveWithAppPolicy(route: Route): Promise<void> {
  const response = await route.fetch()
  const headers = { ...response.headers() }
  const csp = headers["content-security-policy"]
  if (!csp) throw new Error(`${route.request().url()} is served without a policy`)
  headers["content-security-policy"] =
    `${csp.replace("connect-src ", "connect-src http://127.0.0.1:* ws://127.0.0.1:* ")}; ` +
    framesAllowedBy(new URL(route.request().url()).pathname)
  await route.fulfill({ response, headers })
}

export async function openHostPage(
  page: Page,
  options: {
    readonly url: string
    readonly credential: string
    readonly engine?: "chromium" | "webkit"
    readonly keepsPagePolicy?: boolean
  },
): Promise<void> {
  await serveAppSandbox(page)
  await page.addInitScript(gatewayHost, {
    endpoint: options.url.replace(/^http/, "ws"),
    credential: options.credential,
    notices: true,
    zoomSteps: zoom.steps,
  })
  if (options.keepsPagePolicy) {
    await page.context().route(`${options.url}/*.html`, serveWithAppPolicy)
    if (options.engine !== "webkit")
      await page.context().grantPermissions(["local-network-access"])
  } else if (options.engine === "webkit")
    await page.route(`${options.url}${HOST_PAGE}`, serveWithAppPolicy)
  await page.goto(`${options.url}${HOST_PAGE}`, {
    waitUntil: "domcontentloaded",
    timeout: 60_000,
  })
}

type HostGlobals = {
  __fakeHostAppConfirms: HostAsks["appConfirms"]
  __fakeHostAppPlaced: HostAsks["appPlaced"]
  __fakeHostAppOpens: HostAsks["appOpens"]
  __fakeHostAppRemoved: HostAsks["appRemoved"]
  __fakeHostAppCredentials: HostAsks["appCredentials"]
  __fakeHostAppGrantChanges: HostAsks["appGrantChanges"]
  __fakeHostPicked: HostAsks["picked"]
  __fakeHostZooms: HostAsks["zooms"]
  __fakeHostWindowActs: HostAsks["windowActs"]
  __fakeHostReplays: number
  __fakeHostAppAnswers: boolean[]
  __fakeHostPicks: {
    resources: (readonly string[])[]
    programs: (string | null)[]
    appFolders: (AppFolderPick | null)[]
  }
  __fakeHostEmit(event: string, payload: unknown): number
  __TAURI_INTERNALS__: { invoke(command: string, args: unknown): Promise<unknown> }
}

export function desktopHost(page: Page): DesktopHost {
  return {
    asked: () =>
      page.evaluate((): HostAsks => {
        const host = window as unknown as HostGlobals
        return structuredClone({
          appConfirms: host.__fakeHostAppConfirms,
          appPlaced: host.__fakeHostAppPlaced,
          appOpens: host.__fakeHostAppOpens,
          appRemoved: host.__fakeHostAppRemoved,
          appCredentials: host.__fakeHostAppCredentials,
          appGrantChanges: host.__fakeHostAppGrantChanges,
          picked: host.__fakeHostPicked,
          zooms: host.__fakeHostZooms,
          windowActs: host.__fakeHostWindowActs,
          replays: host.__fakeHostReplays,
        })
      }),
    answerApps: (answers) =>
      page.evaluate((queued) => {
        ;(window as unknown as HostGlobals).__fakeHostAppAnswers.push(...queued)
      }, answers),
    queuePicks: (picks) =>
      page.evaluate(
        ({ resources, programs, appFolders }) => {
          const queue = (window as unknown as HostGlobals).__fakeHostPicks
          queue.resources.push(...resources)
          queue.programs.push(...programs)
          queue.appFolders.push(...appFolders)
        },
        {
          resources: [...(picks.resources ?? [])],
          programs: [...(picks.programs ?? [])],
          appFolders: [...(picks.appFolders ?? [])],
        },
      ),
    appGrants: (appId) =>
      page.evaluate(
        (id) =>
          (window as unknown as HostGlobals).__TAURI_INTERNALS__.invoke(
            "installed_app_grants",
            { appId: id },
          ) as Promise<{ requested: string[]; granted: string[] }>,
        appId,
      ),
    appHasCredential: (appId) =>
      page.evaluate(
        (id) =>
          (window as unknown as HostGlobals).__TAURI_INTERNALS__.invoke(
            "installed_app_has_credential",
            { appId: id },
          ) as Promise<boolean>,
        appId,
      ),
    emit: (event, payload) =>
      page.evaluate(
        ({ event, payload }) =>
          (window as unknown as HostGlobals).__fakeHostEmit(event, payload),
        { event, payload },
      ),
  }
}
