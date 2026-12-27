// @vitest-environment jsdom
import { pickedCommands } from "../adapters/picked-commands"
import { act } from "react"
import { Provider } from "react-redux"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { NessaRpcError, type CheckedAppPackage } from "@nessa/client/internal"
import { exportableFile } from "../../widgets/app/ui/sandboxed-document-frame"
import {
  PlaceContentProvider,
  PlaceView,
  SidebarViewProvider,
  type SidebarView,
} from "../../workspace/ui/chrome/sidebar-view"
import { prepareMountedPackage } from "../model/mounted-package"
import {
  focusPane,
  loadWorkspace,
  openAppView,
  openSession,
} from "../../workspace/adapters/store/commands"
import { appItem, paneItemKey } from "../../workspace/model/pane-item"
import { panesOf } from "../../split-panes/model/pane-layout"
import { selectSession } from "../../workspace/adapters/store/selectors"
import { fakeSource, testStore } from "../../workspace/testing"
import { pageOpen } from "../../widgets/app/ui/sandboxed-document-frame"
import { sandboxMethods } from "../../widgets/app/model/sandbox-methods"
import type { AppSessions } from "../adapters/app-sessions"
import { InstalledAppsContext } from "./installed-apps-context"
import { unownedAppChanges } from "./use-app-changes-owner"
import { MountedAppPage } from "./mounted-app-page"
import type { InstalledPlugin } from "@nessa/client/internal"
import { wholeAppView } from "../model/app-views"

const hostMocks = vi.hoisted(() => ({
  hasNativeHost: vi.fn(() => false),
  saveFile: vi.fn(),
  placeInstalledApp: vi.fn(async () => undefined),
  openInstalledApp: vi.fn(async () => undefined),
  stopInstalledApp: vi.fn(async () => undefined),
  runningInstalledApps: vi.fn(async () => [] as string[]),
  installedAppGrants: vi.fn(async () => ({
    requested: ["localCode"],
    granted: ["localCode"],
  })),
  handInstalledAppCredential: vi.fn(async () => undefined),
}))

vi.mock("../../../host", () => hostMocks)

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let activeRoot: Root | undefined
let activeContainer: HTMLDivElement | undefined

afterEach(async () => {
  if (activeRoot) {
    await act(async () => {
      activeRoot?.unmount()
    })
    activeRoot = undefined
  }
  activeContainer?.remove()
  activeContainer = undefined
})

async function flush() {
  for (let i = 0; i < 6; i += 1) {
    await act(async () => {
      await Promise.resolve()
    })
  }
}

function toBase64(text: string): string {
  return btoa(unescape(encodeURIComponent(text)))
}

async function sha256(text: string): Promise<string> {
  const bytes = new TextEncoder().encode(text)
  const digest = await crypto.subtle.digest("SHA-256", bytes)
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("")
}

async function buildStaticPackage(
  appId: string,
  files: Record<string, string>,
  entrypoint = "index.html",
  server?: { entry: string; runtime: "node" | "bun" },
): Promise<CheckedAppPackage> {
  const manifestAssets = await Promise.all(
    Object.entries(files).map(async ([path, content]) => ({
      path,
      sha256: await sha256(content),
      sizeBytes: new TextEncoder().encode(content).byteLength,
    })),
  )
  const manifestJson = JSON.stringify({
    schemaVersion: 1,
    appId,
    packageVersion: "1.0.0",
    entrypoint,
    assets: manifestAssets,
    ...(server ? { server } : {}),
  })
  const digest = await sha256(manifestJson)
  return {
    package: {
      manifest: toBase64(manifestJson),
      assets: Object.entries(files).map(([path, content]) => ({
        path,
        bytes: toBase64(content),
      })),
    },
    review: {
      pluginId: appId,
      packageVersion: "1.0.0",
      entrypoint,
      assetCount: manifestAssets.length,
      digest,
      requestedCapabilities: [],
      desktop: [],
      views: server ? [] : [wholeAppView],
      trust: "local",
      tools: [],
      ...(server ? { server } : {}),
    },
  }
}

describe("prepareMountedPackage (MNTAPP-003)", () => {
  it("verifies manifest/asset digests and inlines relative CSS, classic JS, and img data URIs", async () => {
    const pkg = await buildStaticPackage("student-workspace", {
      "index.html":
        '<!doctype html><link data-href="ignored" href="./app.css" rel="stylesheet"><img data-src="lazy" src="./mark.svg"><script data-type="module" src="./app.js"></script>',
      "app.css": 'body { color: var(--foreground); content: "$\'literal"; }',
      "app.js":
        "const tpl = '<img src=\"https://example.com/x.png\">'; console.log('$&', '$`', \"$'\", tpl);",
      "mark.svg": '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
    })
    const result = await prepareMountedPackage(pkg)
    expect(result.kind).toBe("ready")
    if (result.kind === "ready") {
      expect(result.title).toBe("Student workspace")
      expect(result.html).toContain(
        `<style data-href="ignored">body { color: var(--foreground); content: "$'literal"; }</style>`,
      )
      expect(result.html).toContain(
        `<script data-type="module">const tpl = '<img src="https://example.com/x.png">'; console.log('$&', '$\`', "$'", tpl);</script>`,
      )
      expect(result.html).toContain("data:image/svg+xml;base64,")
    }
  })

  it("preserves deferred timing and classic global scope for multiple <script defer src>", async () => {
    const pkg = await buildStaticPackage("deferred-app", {
      "index.html":
        '<!doctype html><head><script defer src="./lib.js"></script><script defer src="./app.js"></script></head><body><div id="root"></div></body>',
      "lib.js": 'var greeting = "Ready";',
      "app.js": 'document.getElementById("root").textContent = greeting;',
    })
    const result = await prepareMountedPackage(pkg)
    expect(result.kind).toBe("ready")
    if (result.kind === "ready") {
      expect(result.html).toContain(
        '<div id="root"></div><script>var greeting = "Ready";</script><script>document.getElementById("root").textContent = greeting;</script></body>',
      )
    }
  })

  it("rewrites stylesheet asset url() references, preserves id/media, and handles unquoted img src", async () => {
    const pkg = await buildStaticPackage("css-assets-app", {
      "index.html":
        '<!doctype html><link id="theme" rel="stylesheet" media="print" href="./styles/app.css"><img src=img/mark.svg#icon><div class="hero"></div>',
      "styles/app.css":
        '/* url("ignored.png") */ .hero { background-image: url("../img/mark.svg"); mask-image: url(#clip); }',
      "img/mark.svg": '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
    })
    const result = await prepareMountedPackage(pkg)
    expect(result.kind).toBe("ready")
    if (result.kind === "ready") {
      expect(result.html).toContain('<style id="theme" media="print">')
      expect(result.html).toContain('background-image: url("data:image/svg+xml;base64,')
      expect(result.html).toContain("mask-image: url(#clip)")
      expect(result.html).toMatch(
        /<img src="data:image\/svg\+xml;base64,[A-Za-z0-9+/=]+#icon">/,
      )
    }

    const missingCssAsset = await buildStaticPackage("css-missing-app", {
      "index.html": '<link rel="stylesheet" href="./styles/app.css">',
      "styles/app.css": '.hero { background-image: url("missing.svg"); }',
    })
    expect(await prepareMountedPackage(missingCssAsset)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })

    const disabledCss = await buildStaticPackage("disabled-css-app", {
      "index.html": '<link rel="stylesheet" disabled href="./hidden.css">',
      "hidden.css": "body { display: none; }",
    })
    expect(await prepareMountedPackage(disabledCss)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })
  })

  it("resolves srcset, inline style url(), and fallback-text scripts while ignoring comments and textarea", async () => {
    const pkg = await buildStaticPackage("srcset-and-comments", {
      "index.html":
        '<!doctype html><body><!-- <img src="old.png"><link rel="stylesheet" href="old.css"><script src="old.js"></script> --><textarea><img src="example.png"></textarea><img src="mark.svg" srcset="mark.svg 1x, mark.svg 2x"><div style="background-image: url(mark.svg)"></div><script id="boot" src="app.js">/* application bundle */</script></body>',
      "mark.svg": '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
      "app.js": "window.__booted = true;",
    })
    const result = await prepareMountedPackage(pkg)
    expect(result.kind).toBe("ready")
    if (result.kind === "ready") {
      expect(result.html).toContain('<!-- <img src="old.png">')
      expect(result.html).toContain('<textarea>&lt;img src="example.png"&gt;</textarea>')
      expect(result.html).toMatch(
        /srcset="data:image\/svg\+xml;base64,[A-Za-z0-9+/=]+ 1x, data:image\/svg\+xml;base64,[A-Za-z0-9+/=]+ 2x"/,
      )
      expect(result.html).toContain(
        "background-image: url(&quot;data:image/svg+xml;base64,",
      )
      expect(result.html).toContain('<script id="boot">window.__booted = true;</script>')
    }

    const missingSrcset = await buildStaticPackage("missing-srcset", {
      "index.html": '<img src="mark.svg" srcset="mark.svg 1x, missing.svg 2x">',
      "mark.svg": '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
    })
    expect(await prepareMountedPackage(missingSrcset)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })
  })

  it("preserves already-embedded media data URIs while refusing external or non-media sources", async () => {
    const dataImgPkg = await buildStaticPackage("data-img", {
      "index.html": '<img src="data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=">',
    })
    const result = await prepareMountedPackage(dataImgPkg)
    expect(result.kind).toBe("ready")
    if (result.kind === "ready") {
      expect(result.html).toContain(
        '<img src="data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=">',
      )
    }

    const externalImgPkg = await buildStaticPackage("external-img", {
      "index.html": '<img src="https://example.com/pic.png">',
    })
    expect(await prepareMountedPackage(externalImgPkg)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })

    const htmlDataPkg = await buildStaticPackage("html-data-img", {
      "index.html": '<img src="data:text/html;base64,PGgxPmhpPC9oMT4=">',
    })
    expect(await prepareMountedPackage(htmlDataPkg)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })
  })

  it("refuses dynamic server packages cleanly in Slice 1", async () => {
    const pkg = await buildStaticPackage(
      "dynamic-app",
      { "index.html": "<h1>hi</h1>", "server.mjs": "console.log(1)" },
      "index.html",
      { entry: "server.mjs", runtime: "node" },
    )
    const result = await prepareMountedPackage(pkg)
    expect(result).toEqual({ kind: "refused", reason: "dynamic_standalone_only" })
  })

  it("refuses packages whose asset bytes do not match their declared SHA-256", async () => {
    const pkg = await buildStaticPackage("tampered-app", {
      "index.html": "<h1>original</h1>",
    })
    const tampered: CheckedAppPackage = {
      ...pkg,
      package: {
        ...pkg.package,
        assets: [{ path: "index.html", bytes: toBase64("<h1>tampered</h1>") }],
      },
    }
    const result = await prepareMountedPackage(tampered)
    expect(result).toEqual({ kind: "refused", reason: "digest_mismatch" })
  })

  it("refuses relative module scripts, traversal, and unresolvable assets", async () => {
    const modPkg = await buildStaticPackage("mod-app", {
      "index.html": '<script type=module src="./main.mjs"></script>',
      "main.mjs": "export const x = 1",
    })
    expect(await prepareMountedPackage(modPkg)).toEqual({
      kind: "refused",
      reason: "unsupported_module_script",
    })

    const inlineModPkg = await buildStaticPackage("inline-mod-app", {
      "index.html": '<script type="module">import "./app.js"</script>',
      "app.js": "console.log(1)",
    })
    expect(await prepareMountedPackage(inlineModPkg)).toEqual({
      kind: "refused",
      reason: "unsupported_module_script",
    })

    const missingPkg = await buildStaticPackage("missing-ref", {
      "index.html": '<link rel="stylesheet" href="./missing.css">',
    })
    expect(await prepareMountedPackage(missingPkg)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })

    const traversalPkg = await buildStaticPackage("escape-ref", {
      "index.html": '<script src="../outside.js"></script>',
    })
    expect(await prepareMountedPackage(traversalPkg)).toEqual({
      kind: "refused",
      reason: "unresolvable_asset",
    })
  })
})

describe("MountedAppPage (MNTAPP-003)", () => {
  const sandbox = {
    url: "https://sandbox.invalid/proxy.html",
    origin: "https://sandbox.invalid",
  }

  let store = testStore(fakeSource())
  const left = vi.fn()
  const admitted = vi.fn<AppSessions["call"]>(async () => ({}))
  const sessions: AppSessions = {
    want: (_app, _holder, tell) => tell({ type: "sessionOpened" }),
    release: () => false,
    openFeed: () => ({ close: () => {} }),
    call: admitted,
  }

  type Listing =
    | { readonly kind: "reading" }
    | { readonly kind: "ready"; readonly apps: readonly InstalledPlugin[] }

  type Shown = Partial<Parameters<typeof MountedAppPage>[0]>

  async function mountPage(
    appId: string,
    gateway: unknown,
    listing: Listing,
    shown: Shown = {},
  ) {
    activeContainer = document.createElement("div")
    document.body.appendChild(activeContainer)
    activeRoot = createRoot(activeContainer)
    await renderPage(appId, gateway, listing, shown)
    return activeContainer
  }

  const commands = pickedCommands()

  async function renderPage(
    appId: string,
    gateway: unknown,
    listing: Listing,
    shown: Shown = {},
  ) {
    await act(async () => {
      activeRoot?.render(
        <InstalledAppsContext.Provider
          value={{
            gateway: gateway as never,
            outsideKeys: undefined,
            sandbox,
            appSessions: sessions,
            pickedCommands: commands,
            installable: true,
            requestId: () => "req-1",
            listing,
            mountedApps:
              listing.kind === "ready"
                ? listing.apps.filter((a) => a.mountedSidebar)
                : [],
            refresh: vi.fn(),
            setMounted: vi.fn(),
            setUp: vi.fn(),
            update: vi.fn(),
            showSheetIn: vi.fn(),
            changes: unownedAppChanges,
          }}
        >
          <SidebarViewProvider
            value={{
              state: { view: "app", place: "devices", shared: null, appId },
              dispatch: left,
            }}
          >
            <Provider store={store}>
              <MountedAppPage appId={appId} {...shown} />
            </Provider>
          </SidebarViewProvider>
        </InstalledAppsContext.Provider>,
      )
    })
    await flush()
  }

  async function openedFrame() {
    const frame = await vi.waitFor(() => {
      const found = activeContainer?.querySelector("iframe")
      if (!found) throw new Error("no frame yet")
      return found
    })
    const answers: unknown[] = []
    vi.spyOn(frame.contentWindow as Window, "postMessage").mockImplementation(
      (message: unknown) => void answers.push(message),
    )
    const say = (data: unknown) =>
      act(async () => {
        window.dispatchEvent(
          new MessageEvent("message", {
            data,
            source: frame.contentWindow,
            origin: sandbox.origin,
          }),
        )
      })
    await vi.waitFor(async () => {
      await say({ jsonrpc: "2.0", method: sandboxMethods.proxyReady, params: {} })
      if (answers.length === 0) throw new Error("the page is not listening yet")
    })
    const ask = async (id: number, asked: { sessionId: string; opens?: string }) => {
      await say({
        jsonrpc: "2.0",
        id,
        method: pageOpen,
        params: { kind: "session", ...asked },
      })
      return vi.waitFor(() => {
        const answer = answers.find((each) => (each as { id?: unknown }).id === id)
        if (answer === undefined) throw new Error(`no answer to ${id} yet`)
        return answer
      }, 10_000)
    }
    return { frame, ask }
  }

  it("[APPREF-001|test|window-opens-own-chat] shows the chat the gateway admits, and none it refuses", async () => {
    store = testStore(fakeSource())
    await store.dispatch(loadWorkspace())
    const projectId = selectSession(store.getState(), "b")?.channelId
    expect(projectId).toBeDefined()
    const pkg = await buildStaticPackage("open-notes", { "index.html": "<p>notes</p>" })
    const listing = (own: string | undefined): Listing => ({
      kind: "ready",
      apps: [
        {
          pluginId: "open-notes",
          packageVersion: "1.0.0",
          digest: pkg.review.digest,
          views: [wholeAppView],
          commands: [],
          mountedSidebar: true,
          setup: { projectId: own } as InstalledPlugin["setup"],
        },
      ],
    })
    const gateway = { read: vi.fn().mockResolvedValue(pkg) }
    const shown = () => JSON.stringify(store.getState().workspace.panes)
    const before = shown()
    const onOpened = vi.fn()
    await mountPage("open-notes", gateway, listing(projectId), { onOpened })
    admitted.mockRejectedValueOnce(new NessaRpcError("not_found", "", undefined))
    const page = await openedFrame()
    expect(await page.ask(1, { sessionId: "b" })).toMatchObject({
      id: 1,
      error: { message: "not_focused" },
    })
    page.frame.focus()
    expect(await page.ask(2, { sessionId: "b" })).toMatchObject({
      id: 2,
      error: { message: "not_found" },
    })
    expect(admitted).toHaveBeenCalledWith("open-notes", "window.show", {
      kind: "session",
      sessionId: "b",
    })
    expect(shown()).toBe(before)
    expect(left).not.toHaveBeenCalled()
    expect(onOpened).not.toHaveBeenCalled()
    expect(await page.ask(3, { sessionId: "b" })).toEqual({
      jsonrpc: "2.0",
      id: 3,
      result: {},
    })
    expect(shown()).toContain('"s:b"')
    expect(left).toHaveBeenCalledWith({ type: "workspaceMoved" })
    expect(onOpened).toHaveBeenCalledOnce()

    left.mockClear()
    const other = Object.keys(store.getState().workspace.sessions).find(
      (id) => id !== "b" && selectSession(store.getState(), id)?.channelId === projectId,
    )
    if (other === undefined) throw new Error("no second chat in the project")
    await renderPage("open-notes", gateway, listing(projectId), { place: "pane" })
    const pane = await openedFrame()
    pane.frame.focus()
    expect(await pane.ask(4, { sessionId: other })).toEqual({
      jsonrpc: "2.0",
      id: 4,
      result: {},
    })
    expect(shown()).toContain('"s:b"')
    expect(shown()).toContain(`"s:${other}"`)
    expect(left).not.toHaveBeenCalled()
  })

  it("[APPREF-003|test|takes-the-pages-pane] [APPREF-004|test|acting-elsewhere-ends-it] shows a chat in the page's pane after a pick, until the person acts", async () => {
    store = testStore(fakeSource())
    await store.dispatch(loadWorkspace())
    const [first, second] = Object.keys(store.getState().workspace.sessions)
    if (first === undefined || second === undefined) throw new Error("two chats needed")
    const page = { appId: "aside-notes", view: wholeAppView.id }
    store.dispatch(openSession({ sessionId: first }))
    store.dispatch(openAppView({ app: page, beside: true }))
    const pkg = await buildStaticPackage("aside-notes", { "index.html": "<p>hi</p>" })
    const listing: Listing = {
      kind: "ready",
      apps: [
        {
          pluginId: "aside-notes",
          packageVersion: "1.0.0",
          digest: pkg.review.digest,
          views: [wholeAppView],
          commands: [],
          mountedSidebar: false,
        },
      ],
    }
    await mountPage("aside-notes", { read: vi.fn().mockResolvedValue(pkg) }, listing, {
      place: "pane",
    })
    const { ask } = await openedFrame()
    const items = () => {
      const { panes } = store.getState().workspace
      return panes ? panesOf(panes).map((pane) => pane.item) : []
    }
    const pick = () => {
      commands.pick(page, {
        id: "start",
        reference: { kind: "session", sessionId: first },
      })
      commands.take(page)
    }
    const here = { sessionId: second, opens: "here" }
    const notFocused = { error: { message: "not_focused" } }
    expect(await ask(1, here)).toMatchObject(notFocused)
    pick()
    commands.personActed()
    expect(await ask(2, here)).toMatchObject(notFocused)
    pick()
    const { panes } = store.getState().workspace
    const [chatPane, pagePane] = panes ? panesOf(panes) : []
    if (!chatPane || !pagePane) throw new Error("two panes needed")
    store.dispatch(focusPane({ pane: chatPane.key }))
    expect(items()).toEqual([`s:${first}`, paneItemKey(appItem(page))])
    expect(await ask(3, { ...here, opens: "over" })).toMatchObject({
      error: { message: "invalid_request" },
    })
    expect(await ask(4, here)).toEqual({ jsonrpc: "2.0", id: 4, result: {} })
    expect(admitted).toHaveBeenLastCalledWith("aside-notes", "window.show", {
      kind: "session",
      sessionId: second,
    })
    expect(items()).toEqual([`s:${first}`, `s:${second}`])
    expect(store.getState().workspace.panes?.focused).toBe(pagePane.key)
    expect(commands.openPass(page)).toBeUndefined()
  })

  it("reloads a mounted app when an update installs a new digest, and not otherwise", async () => {
    const first = await buildStaticPackage("update-notes", {
      "index.html": "<h1>first</h1>",
    })
    const second = await buildStaticPackage("update-notes", {
      "index.html": "<h1>second</h1>",
    })
    const read = vi.fn().mockResolvedValue(first)
    const gateway = { read }
    const listed = (digest: string): Listing => ({
      kind: "ready",
      apps: [
        {
          pluginId: "update-notes",
          packageVersion: "1.0.0",
          digest,
          views: [wholeAppView],
          commands: [],
          mountedSidebar: true,
        },
      ],
    })
    await mountPage("update-notes", gateway, listed(first.review.digest))
    expect(read).toHaveBeenCalledTimes(1)
    const firstFrame = await vi.waitFor(() => {
      const shown = activeContainer?.querySelector(
        '[data-mounted-app-frame="update-notes"]',
      )
      expect(shown).not.toBeNull()
      return shown
    })

    await renderPage("update-notes", gateway, listed(first.review.digest))
    expect(read).toHaveBeenCalledTimes(1)

    read.mockResolvedValue(second)
    await renderPage("update-notes", gateway, listed(second.review.digest))
    expect(read).toHaveBeenCalledTimes(2)
    await vi.waitFor(() => {
      const shown = activeContainer?.querySelector(
        '[data-mounted-app-frame="update-notes"]',
      )
      expect(shown).not.toBeNull()
      expect(shown).not.toBe(firstFrame)
    })

    await renderPage("update-notes", gateway, listed(second.review.digest))
    expect(read).toHaveBeenCalledTimes(2)
  })

  it("[APPPANE-004|unit|app-gone-in-pane] says in the pane that the app or its page is gone", async () => {
    const pkg = await buildStaticPackage("pane-notes", { "index.html": "<h1>notes</h1>" })
    const gateway = { read: vi.fn().mockResolvedValue(pkg) }
    const listed = (views: InstalledPlugin["views"]): Listing => ({
      kind: "ready",
      apps: [
        {
          pluginId: "pane-notes",
          packageVersion: "1.0.0",
          digest: pkg.review.digest,
          views,
          commands: [],
        },
      ],
    })
    const pane = { view: "main", place: "pane" } as const
    const container = await mountPage("pane-notes", gateway, listed([wholeAppView]), pane)
    const state = () =>
      container
        .querySelector("[data-mounted-app-state]")
        ?.getAttribute("data-mounted-app-state")
    const frame = () => container.querySelector('[data-mounted-app-frame="pane-notes"]')
    await vi.waitFor(() => expect(frame()).not.toBeNull())
    expect(state()).toBeUndefined()

    await renderPage(
      "pane-notes",
      gateway,
      listed([{ ...wholeAppView, id: "home" }]),
      pane,
    )
    expect(state()).toBe("view_removed")
    expect(frame()).toBeNull()

    await renderPage("pane-notes", gateway, { kind: "ready", apps: [] }, pane)
    expect(state()).toBe("not_installed")

    await renderPage("pane-notes", gateway, { kind: "reading" }, pane)
    await vi.waitFor(() => expect(frame()).not.toBeNull())

    const other = { ...pane, view: "aside" }
    await renderPage("pane-notes", gateway, { kind: "reading" }, other)
    await vi.waitFor(() => expect(state()).toBe("view_removed"))
  })

  it("renders a single Open standalone action for dynamic apps and prepares missing credentials", async () => {
    vi.clearAllMocks()
    const basePkg = await buildStaticPackage(
      "dynamic-app",
      { "index.html": "<h1>hi</h1>", "server.mjs": "console.log(1)" },
      "index.html",
      { entry: "server.mjs", runtime: "node" },
    )
    const dynamicPkg: CheckedAppPackage = {
      ...basePkg,
      review: { ...basePkg.review, requestedCapabilities: ["sessions.read"] },
    }
    const issueCredential = vi.fn().mockResolvedValue({
      credential: "cred-secret",
      expiresAtSeconds: 1_798_761_600,
    })
    const container = await mountPage(
      "dynamic-app",
      { read: vi.fn().mockResolvedValue(dynamicPkg), issueCredential },
      {
        kind: "ready",
        apps: [
          {
            pluginId: "dynamic-app",
            packageVersion: "1.0.0",
            digest: "0".repeat(64),
            views: [wholeAppView],
            commands: [],
            mountedSidebar: true,
          },
        ],
      },
    )
    expect(
      container.querySelector('[data-mounted-app-state="dynamic_standalone_only"]'),
    ).not.toBeNull()
    const standaloneButtons = [...container.querySelectorAll("button")].filter(
      (btn) => btn.textContent?.trim() === "Open standalone",
    )
    expect(standaloneButtons).toHaveLength(1)

    await act(async () => {
      standaloneButtons[0]?.click()
    })
    await flush()

    expect(hostMocks.placeInstalledApp).toHaveBeenCalledWith(
      "dynamic-app",
      dynamicPkg.package,
      dynamicPkg.review.digest,
    )
    expect(issueCredential).toHaveBeenCalledWith(
      "dynamic-app",
      "req-1",
      dynamicPkg.review.digest,
    )
    expect(hostMocks.handInstalledAppCredential).toHaveBeenCalledWith(
      "dynamic-app",
      "cred-secret",
      1_798_761_600,
    )
    expect(hostMocks.openInstalledApp).toHaveBeenCalledWith(
      "dynamic-app",
      dynamicPkg.package,
      dynamicPkg.review.digest,
    )
  })

  it("distinguishes plugin_not_installed from transient unavailable errors", async () => {
    const first = await mountPage(
      "gone-app",
      {
        read: vi
          .fn()
          .mockRejectedValue(new NessaRpcError("plugin_not_installed", "missing")),
      },
      { kind: "reading" },
    )
    expect(first.querySelector('[data-mounted-app-state="not_installed"]')).not.toBeNull()

    await act(async () => {
      activeRoot?.unmount()
    })
    activeRoot = undefined
    activeContainer?.remove()

    const second = await mountPage(
      "offline-app",
      { read: vi.fn().mockRejectedValue(new Error("offline")) },
      { kind: "reading" },
    )
    expect(second.querySelector('[data-mounted-app-state="unavailable"]')).not.toBeNull()
    const retryButtons = [...second.querySelectorAll("button")].filter(
      (btn) => btn.textContent?.trim() === "Try again",
    )
    expect(retryButtons).toHaveLength(1)
  })

  it("validates host-mediated export files and rejects unsafe filenames or MIME types", () => {
    expect(
      exportableFile({
        filename: "weak-spots-anki.csv",
        mime: "text/csv;charset=utf-8",
        content: "Front,Back,Tags\nQ,A,bio",
      }),
    ).toEqual({
      filename: "weak-spots-anki.csv",
      mime: "text/csv;charset=utf-8",
      content: "Front,Back,Tags\nQ,A,bio",
    })
    expect(
      exportableFile({
        filename: "../escape.csv",
        mime: "text/csv",
        content: "a,b",
      }),
    ).toBeUndefined()
    expect(
      exportableFile({
        filename: "payload.html",
        mime: "text/html",
        content: "<script>alert(1)</script>",
      }),
    ).toBeUndefined()
  })

  it("keeps mounted apps alive while hidden across view switches and unmounts them when unpinned", async () => {
    let mounts = 0
    function Probe({ id }: { id: string }) {
      const [ref] = [
        (() => {
          mounts += 1
          return id
        })(),
      ]
      return <div data-probe={ref} />
    }
    const render = (state: SidebarView["state"], mountedAppIds: readonly string[]) => (
      <SidebarViewProvider value={{ state, dispatch: vi.fn() }}>
        <PlaceContentProvider
          views={{ library: <div data-library-probe /> }}
          appView={({ appId }) => <Probe id={appId} />}
          mountedAppIds={mountedAppIds}
        >
          <PlaceView />
        </PlaceContentProvider>
      </SidebarViewProvider>
    )

    activeContainer = document.createElement("div")
    document.body.appendChild(activeContainer)
    activeRoot = createRoot(activeContainer)

    await act(async () => {
      activeRoot?.render(
        render(
          {
            view: "app",
            place: "devices",
            shared: null,
            appId: "student-workspace",
          },
          ["student-workspace"],
        ),
      )
    })
    const firstNode = activeContainer.querySelector('[data-probe="student-workspace"]')
    expect(firstNode).not.toBeNull()
    expect(
      activeContainer.querySelector('[data-cover="place-view"][data-place="app"]'),
    ).not.toBeNull()
    const mountCountAfterOpen = mounts

    await act(async () => {
      activeRoot?.render(
        render({ view: "tasks", place: "devices", shared: null, appId: null }, [
          "student-workspace",
        ]),
      )
    })
    expect(activeContainer.querySelector('[data-cover="place-view"]')).toBeNull()
    expect(activeContainer.querySelector('[data-probe="student-workspace"]')).toBe(
      firstNode,
    )
    expect(
      activeContainer.querySelector('[data-place="app"]')?.hasAttribute("hidden"),
    ).toBe(true)

    await act(async () => {
      activeRoot?.render(
        render(
          {
            view: "app",
            place: "devices",
            shared: null,
            appId: "student-workspace",
          },
          ["student-workspace"],
        ),
      )
    })
    expect(activeContainer.querySelector('[data-probe="student-workspace"]')).toBe(
      firstNode,
    )
    expect(mounts).toBeGreaterThanOrEqual(mountCountAfterOpen)

    await act(async () => {
      activeRoot?.render(
        render({ view: "tasks", place: "devices", shared: null, appId: null }, []),
      )
    })
    expect(activeContainer.querySelector('[data-probe="student-workspace"]')).toBeNull()
  })
})
