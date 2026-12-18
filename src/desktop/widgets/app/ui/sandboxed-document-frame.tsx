import { useEffect, useRef, useState } from "react"
import { appDocument, cspPolicy } from "../model/csp"
import { sandboxMethods } from "../model/sandbox-methods"
import { proxyFrameSandbox } from "../adapters/dom/sandbox-origin"
import type { SandboxOrigin } from "../application/ports"

export const pageOpenLink = "ui/open-link"
export const hostContextNotification = "nessa/host-context"

const noNetwork = { connect: [], resource: [], baseUri: [] } as const
const PROXY_READY_TIMEOUT_MS = 15_000

const NESSA_HOST_TOKENS = [
  "--background",
  "--foreground",
  "--muted",
  "--muted-foreground",
  "--accent",
  "--border",
  "--desktop-sidebar-material",
  "--desktop-pane-fill",
  "--desktop-card-rim",
  "--desktop-radius",
  "--desktop-radius-sm",
  "--desktop-ink-2",
  "--desktop-muted",
  "--desktop-faint",
  "--desktop-hover",
  "--desktop-selected",
  "--nessa-font-sans",
  "--font-sans",
  "--font-mono",
] as const

const linkScript = `<script>(function(){
document.addEventListener("click",function(event){
var link=event.target&&event.target.closest?event.target.closest("a[href]"):null;
if(!link||link.hasAttribute("download"))return;
var url;try{url=new URL(link.getAttribute("href"),"https://page.invalid/")}catch(e){return}
if(url.protocol!=="https:"&&url.protocol!=="http:"&&url.protocol!=="mailto:")return;
if(url.host==="page.invalid")return;
event.preventDefault();
parent.postMessage({jsonrpc:"2.0",method:"${pageOpenLink}",params:{url:url.href}},"*")
},true)})()</script>`

function sanitizeCssValue(value: string): string {
  return value.replace(/[<>};]/g, "").trim()
}

export function readNessaHostTheme(doc: Document): {
  readonly theme: "light" | "dark"
  readonly tokens: Readonly<Record<string, string>>
} {
  const root = doc.documentElement
  const surface = doc.querySelector("[data-surface]")
  const surfaceTheme = surface?.getAttribute("data-desktop-theme")
  const rootTheme = root.getAttribute("data-theme")
  const theme: "light" | "dark" =
    surfaceTheme === "dark" ||
    (surfaceTheme !== "light" &&
      (rootTheme === "dark" || root.classList.contains("dark")))
      ? "dark"
      : "light"
  const surfaceStyle = surface ? doc.defaultView?.getComputedStyle(surface) : undefined
  const rootStyle = doc.defaultView?.getComputedStyle(root)
  const tokens: Record<string, string> = {}
  for (const name of NESSA_HOST_TOKENS) {
    const raw =
      surfaceStyle?.getPropertyValue(name) || rootStyle?.getPropertyValue(name) || ""
    const value = sanitizeCssValue(raw)
    if (value) tokens[name] = value
  }
  return { theme, tokens }
}

function hostTokensStyle(
  theme: "light" | "dark",
  tokens: Readonly<Record<string, string>>,
): string {
  const entries = Object.entries(tokens)
    .map(([key, value]) => `${key}:${value};`)
    .join("")
  return `<style id="nessa-host-tokens">:root{color-scheme:${theme};${entries}}</style>`
}

export function sandboxedDocument(
  html: string,
  hostTheme?: {
    readonly theme: "light" | "dark"
    readonly tokens: Readonly<Record<string, string>>
  },
): string {
  const prefix = hostTheme
    ? hostTokensStyle(hostTheme.theme, hostTheme.tokens) + linkScript
    : linkScript
  return appDocument(prefix + html, noNetwork)
}

export function openableLink(url: unknown): string | undefined {
  if (typeof url !== "string") return undefined
  try {
    const parsed = new URL(url)
    return ["https:", "http:", "mailto:"].includes(parsed.protocol)
      ? parsed.href
      : undefined
  } catch {
    return undefined
  }
}

function methodOf(data: unknown): { method: string; params: unknown } | undefined {
  if (!data || typeof data !== "object") return undefined
  const message = data as { method?: unknown; params?: unknown }
  return typeof message.method === "string"
    ? { method: message.method, params: message.params }
    : undefined
}

export function SandboxedDocumentFrame({
  html,
  title,
  sandbox,
  className = "artifact-frame",
  injectHostTokens = false,
  onOpenLink,
  onReady,
  onTimeout,
  onCrashed,
  dataAttributes,
}: {
  html: string
  title: string
  sandbox: SandboxOrigin
  className?: string
  injectHostTokens?: boolean
  onOpenLink?: (url: string) => void
  onReady?: () => void
  onTimeout?: () => void
  onCrashed?: () => void
  dataAttributes?: Readonly<Record<string, string>>
}) {
  const frame = useRef<HTMLIFrameElement>(null)
  const [remounts, setRemounts] = useState(0)
  const ready = useRef(false)
  const injectRef = useRef(injectHostTokens)
  injectRef.current = injectHostTokens
  const callbacks = useRef({ onOpenLink, onReady, onTimeout, onCrashed })
  callbacks.current = { onOpenLink, onReady, onTimeout, onCrashed }

  useEffect(() => {
    const element = frame.current
    const view = element?.ownerDocument.defaultView
    if (!element || !view) return
    ready.current = false

    const deadline = view.setTimeout(() => {
      if (!ready.current) callbacks.current.onTimeout?.()
    }, PROXY_READY_TIMEOUT_MS)

    const listener = (event: MessageEvent) => {
      if (event.source !== element.contentWindow || event.origin !== sandbox.origin)
        return
      const message = methodOf(event.data)
      if (!message) return
      if (message.method === sandboxMethods.proxyReady) {
        view.clearTimeout(deadline)
        ready.current = true
        const hostTheme = injectRef.current
          ? readNessaHostTheme(element.ownerDocument)
          : undefined
        element.contentWindow?.postMessage(
          {
            jsonrpc: "2.0",
            method: sandboxMethods.resourceReady,
            params: {
              html: sandboxedDocument(html, hostTheme),
              policy: cspPolicy(noNetwork),
              allow: "",
              checkWithin: 10_000,
            },
          },
          sandbox.origin,
        )
        callbacks.current.onReady?.()
      } else if (message.method === sandboxMethods.appLeft) {
        ready.current = false
        if (callbacks.current.onCrashed) callbacks.current.onCrashed()
        else setRemounts((count) => count + 1)
      } else if (
        message.method === pageOpenLink &&
        view.document.activeElement === element
      ) {
        const url = openableLink((message.params as { url?: unknown } | undefined)?.url)
        if (url) callbacks.current.onOpenLink?.(url)
      }
    }

    view.addEventListener("message", listener)

    return () => {
      view.clearTimeout(deadline)
      view.removeEventListener("message", listener)
    }
  }, [sandbox, html, remounts])

  useEffect(() => {
    if (!injectHostTokens || typeof MutationObserver === "undefined") return
    const element = frame.current
    if (!element) return
    const doc = element.ownerDocument
    const sendHostContext = () => {
      if (!ready.current) return
      const next = readNessaHostTheme(doc)
      element.contentWindow?.postMessage(
        {
          jsonrpc: "2.0",
          method: hostContextNotification,
          params: next,
        },
        sandbox.origin,
      )
    }
    const observer = new MutationObserver(() => sendHostContext())
    observer.observe(doc.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme", "class"],
    })
    const surface = doc.querySelector("[data-surface]")
    if (surface) {
      observer.observe(surface, {
        attributes: true,
        attributeFilter: ["data-desktop-theme", "data-surface", "class"],
      })
    }
    return () => {
      observer.disconnect()
    }
  }, [injectHostTokens, sandbox])

  return (
    <iframe
      key={`${sandbox.url}:${remounts}:${html}`}
      ref={frame}
      className={className}
      title={title}
      src={sandbox.url}
      sandbox={proxyFrameSandbox}
      referrerPolicy="no-referrer"
      {...dataAttributes}
    />
  )
}
