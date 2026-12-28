import type { HostKind } from "../../../../../host/features"
import type { SandboxOrigin } from "../../application/ports"
import type { PageContext } from "../../model/host-context"

export const proxyFrameSandbox = "allow-scripts allow-same-origin"

export const proxyFrameAllow = "microphone *"

export const sandboxMetaName = "nessa-app-sandbox"

export function sandboxFor(
  host: HostKind,
  document: Document,
  schemeRegistered: boolean,
): SandboxOrigin | undefined {
  switch (host) {
    case "browser":
      return pageSandbox(document)
    case "other":
      return desktopSandbox(
        document,
        {
          url: "http://nessa-sandbox.localhost/proxy.html",
          origin: "http://nessa-sandbox.localhost",
        },
        schemeRegistered,
      )
    case "macos":
    case "linux":
      return desktopSandbox(
        document,
        {
          url: "nessa-sandbox://localhost/proxy.html",
          origin: "nessa-sandbox://localhost",
        },
        schemeRegistered,
      )
  }
}

function desktopSandbox(
  document: Document,
  scheme: SandboxOrigin,
  schemeRegistered: boolean,
): SandboxOrigin | undefined {
  if (schemeRegistered) return scheme
  return pageSandbox(document)
}

export function pageSandbox(document: Document): SandboxOrigin | undefined {
  const named = document
    .querySelector(`meta[name="${sandboxMetaName}"]`)
    ?.getAttribute("content")
  if (!named) return undefined
  let url: URL
  try {
    url = new URL(named)
  } catch {
    return undefined
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return undefined
  if (url.origin === document.location.origin) return undefined
  return { url: url.href, origin: url.origin }
}

export function platformFor(host: HostKind): PageContext["platform"] {
  return host === "browser" ? "web" : "desktop"
}
