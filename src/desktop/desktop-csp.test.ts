import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"

interface TauriSecurityConfig {
  readonly app: {
    readonly security: {
      readonly csp: string | null
      readonly devCsp?: string | null
      readonly dangerousDisableAssetCspModification?: readonly string[]
    }
  }
}

interface GatewayPortsTable {
  readonly stages: Readonly<Record<string, number>>
}

function readJson<T>(relativePath: string): T {
  return JSON.parse(readFileSync(resolve(process.cwd(), relativePath), "utf8")) as T
}

function parseCsp(policy: string): ReadonlyMap<string, readonly string[]> {
  const directives = new Map<string, readonly string[]>()
  for (const raw of policy.split(";")) {
    const trimmed = raw.trim()
    if (trimmed === "") continue
    const [name, ...values] = trimmed.split(/\s+/)
    expect(directives.has(name), `duplicate CSP directive: ${name}`).toBe(false)
    directives.set(name, values)
  }
  return directives
}

const DESKTOP_CONFIGS = [
  "src-tauri/tauri.conf.json",
  "src-tauri/panel/tauri.conf.json",
] as const

describe("outer desktop CSP contract", () => {
  const configs = DESKTOP_CONFIGS.map((path) => ({
    path,
    parsed: readJson<TauriSecurityConfig>(path),
  }))

  it("keeps desktop and panel outer CSP identical", () => {
    const [desktop, panel] = configs
    expect(desktop.parsed.app.security.csp).toBeTypeOf("string")
    expect(panel.parsed.app.security.csp).toBe(desktop.parsed.app.security.csp)
    expect(desktop.parsed.app.security.devCsp).toBeNull()
    expect(panel.parsed.app.security.devCsp).toBeNull()
    expect(desktop.parsed.app.security.dangerousDisableAssetCspModification).toEqual([
      "style-src",
    ])
    expect(panel.parsed.app.security.dangerousDisableAssetCspModification).toEqual([
      "style-src",
    ])
  })

  it.each(configs)("enforces hardening invariants in $path", ({ parsed }) => {
    const policy = parsed.app.security.csp
    expect(policy).toBeTypeOf("string")
    const directives = parseCsp(policy ?? "")

    expect(directives.get("default-src")).toEqual(["'self'"])
    expect(directives.get("script-src")).toEqual(["'self'", "'wasm-unsafe-eval'"])
    expect(directives.get("script-src")).not.toContain("'unsafe-eval'")
    expect(directives.get("script-src")).not.toContain("'unsafe-inline'")
    expect(directives.get("style-src")).toEqual(["'self'", "'unsafe-inline'"])
    expect(directives.get("font-src")).toEqual(["'self'", "data:"])
    expect(directives.get("worker-src")).toEqual(["'self'"])
    expect(directives.get("object-src")).toEqual(["'none'"])
    expect(directives.get("base-uri")).toEqual(["'self'"])
    expect(directives.get("manifest-src")).toEqual(["'none'"])
    expect(directives.get("frame-src")).toEqual([
      "nessa-sandbox:",
      "http://nessa-sandbox.localhost",
    ])
    expect(directives.get("frame-ancestors")).toEqual(["'none'"])
    expect(directives.get("form-action")).toEqual(["'none'"])

    for (const [name, sources] of directives) {
      expect(sources, `${name} must not permit wildcard *`).not.toContain("*")
      expect(sources, `${name} must not permit arbitrary plaintext http:`).not.toContain(
        "http:",
      )
      expect(sources, `${name} must not permit arbitrary plaintext ws:`).not.toContain(
        "ws:",
      )
      expect(sources, `${name} must not permit 'unsafe-eval'`).not.toContain(
        "'unsafe-eval'",
      )
    }
  })

  it.each(configs)(
    "[CHATVIDEO-007|test|policy-allows-held-media] plays media only from the app and the window's own object URLs in $path",
    ({ parsed }) => {
      const directives = parseCsp(parsed.app.security.csp ?? "")
      expect(directives.get("media-src")).toEqual(["'self'", "blob:", "data:"])
    },
  )

  it.each(configs)(
    "omits unused asset protocol schemes from img-src and preserves verified image sources in $path",
    ({ parsed }) => {
      const directives = parseCsp(parsed.app.security.csp ?? "")
      const imgSrc = directives.get("img-src")
      expect(imgSrc).toEqual(["'self'", "blob:", "data:", "https:"])
      expect(imgSrc).not.toContain("asset:")
      expect(imgSrc).not.toContain("http://asset.localhost")
    },
  )

  it.each(configs)(
    "permits verified loopback, IPC, and secure remote gateway destinations in connect-src for $path",
    ({ parsed }) => {
      const directives = parseCsp(parsed.app.security.csp ?? "")
      const connectSrc = directives.get("connect-src")
      expect(connectSrc).toEqual([
        "'self'",
        "blob:",
        "ipc:",
        "http://ipc.localhost",
        "ws://127.0.0.1:*",
        "http://127.0.0.1:*",
        "https:",
        "wss:",
      ])

      const table = readJson<GatewayPortsTable>("protocol/defaults/gateway-ports.json")
      for (const [stage, port] of Object.entries(table.stages)) {
        for (const scheme of ["ws", "http"]) {
          expect(
            connectSrc?.includes(`${scheme}://127.0.0.1:${port}`) ||
              connectSrc?.includes(`${scheme}://127.0.0.1:*`),
            `connect-src must permit ${scheme}://127.0.0.1:${port} for ${stage}`,
          ).toBe(true)
        }
      }
    },
  )
})
