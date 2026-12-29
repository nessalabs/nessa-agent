import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import type { Browser, BrowserContext, Page } from "playwright"
import type { ProcessSpec, Window, WindowEngine } from "./api.ts"
import { evalRoot } from "./capabilities.ts"
import { STOP_GRACE_MS } from "./gateway-env.ts"
import { WorldStopping } from "./people.ts"
import type { Timer } from "./time.ts"

export const WINDOW_ENGINES: readonly WindowEngine[] = ["chromium", "webkit"]

export const windowProcess = (engine: WindowEngine) => `window.${engine}`

const KEPT_FROM_HOST = ["PATH", "DISPLAY", "XDG_RUNTIME_DIR"]

export function browserProcess(options: {
  readonly engine: WindowEngine
  readonly executable: string
  readonly root: string
  readonly controlDir: string
  readonly needs: readonly string[]
  readonly host: Readonly<Record<string, string | undefined>>
  readonly timer: Timer
}): ProcessSpec {
  const endpoint = join(options.controlDir, `${windowProcess(options.engine)}.endpoint`)
  const env: Record<string, string> = {}
  for (const name of KEPT_FROM_HOST) {
    const value = options.host[name]
    if (value !== undefined) env[name] = value
  }
  return {
    name: windowProcess(options.engine),
    needs: options.needs,
    command: process.execPath,
    args: [
      join(evalRoot, "src/window-browser.ts"),
      options.engine,
      endpoint,
      options.executable,
    ],
    env: { ...env, HOME: options.root, TMPDIR: options.root },
    graceMs: STOP_GRACE_MS,
    startTimeoutMs: 60_000,
    ready: async (child, abort) => {
      while (!abort.aborted && endpointPid(endpoint) !== child.pid)
        await options.timer.sleep(50, abort)
    },
  }
}

function endpointPid(path: string): number | undefined {
  if (!existsSync(path)) return undefined
  return Number(readFileSync(path, "utf8").split("\n")[0])
}

export function browserEndpoint(controlDir: string, engine: WindowEngine): string {
  const lines = readFileSync(
    join(controlDir, `${windowProcess(engine)}.endpoint`),
    "utf8",
  ).split("\n")
  return lines[1].trim()
}

export type SignIn = (page: Page) => Promise<void>

export type Windows = {
  open(
    engine: WindowEngine,
    signIn: SignIn,
    options?: { readonly bypassCSP?: boolean; readonly userAgent?: string },
  ): Promise<Window>
  close(): Promise<void>
}

function isFaviconUrl(url: string): boolean {
  try {
    return new URL(url).pathname === "/favicon.ico"
  } catch {
    return false
  }
}

async function load() {
  return import("playwright")
}

export type OpenWindowOptions = {
  readonly bypassCSP?: boolean
  readonly userAgent?: string
  readonly onContextOpen?: (context: BrowserContext) => void
  readonly onContextClose?: (context: BrowserContext) => void
}

function hostUserAgent(browser: Browser, engine: WindowEngine): string | undefined {
  if (engine !== "webkit" || process.platform === "darwin") return undefined
  return `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/${browser.version()} Safari/605.1.15`
}

export async function openWindowOn(
  browser: Browser,
  engine: WindowEngine,
  signIn: SignIn,
  openOptions?: OpenWindowOptions,
): Promise<Window> {
  const userAgent = openOptions?.userAgent ?? hostUserAgent(browser, engine)
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    ...(openOptions?.bypassCSP ? { bypassCSP: true } : {}),
    ...(userAgent ? { userAgent } : {}),
  })
  openOptions?.onContextOpen?.(context)
  const errors: string[] = []
  try {
    const page = await context.newPage()
    page.on("pageerror", (error) => errors.push(error.message))
    page.on("console", (message) => {
      if (message.type() !== "error") return
      const url = message.location().url
      if (url && isFaviconUrl(url)) return
      errors.push(
        url && message.text().startsWith("Failed to load resource:")
          ? `${message.text()} (${url})`
          : message.text(),
      )
    })
    await signIn(page)
    return {
      engine,
      page,
      errors: () => [...errors],
      close: async () => {
        openOptions?.onContextClose?.(context)
        await context.close()
      },
    }
  } catch (error) {
    openOptions?.onContextClose?.(context)
    await context.close().catch(() => {})
    throw error
  }
}

export function windows(controlDir: string): Windows {
  const browsers = new Map<WindowEngine, Promise<Browser>>()
  const contexts = new Set<BrowserContext>()
  let closed = false
  const browser = (engine: WindowEngine) => {
    let held = browsers.get(engine)
    if (held === undefined) {
      const connecting = load().then(async (playwright) => {
        const connected = await playwright[engine].connect(
          browserEndpoint(controlDir, engine),
        )
        connected.on("disconnected", () => {
          if (browsers.get(engine) === connecting) browsers.delete(engine)
        })
        return connected
      })
      connecting.catch(() => {
        if (browsers.get(engine) === connecting) browsers.delete(engine)
      })
      held = connecting
      browsers.set(engine, held)
    }
    return held
  }
  return {
    async open(engine, signIn, openOptions) {
      if (closed) throw new WorldStopping()
      return openWindowOn(await browser(engine), engine, signIn, {
        ...openOptions,
        onContextOpen: (context) => contexts.add(context),
        onContextClose: (context) => contexts.delete(context),
      })
    },
    async close() {
      closed = true
      await Promise.allSettled([...contexts].map((context) => context.close()))
      contexts.clear()
      const held = [...browsers.values()]
      browsers.clear()
      await Promise.allSettled(
        held.map(async (pending) => (await pending).close().catch(() => {})),
      )
    },
  }
}
