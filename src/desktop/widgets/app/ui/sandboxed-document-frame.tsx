import { useEffect, useRef, useState } from "react"
import {
  longestTimerMs,
  pageMessages,
  pageTokensCss,
  pageTokensStyleId,
  type PageHostContext,
} from "@nessa/client/internal"
import { appDocument, cspPolicy } from "../model/csp"
import { framePressed, holdsItsPress, type FramePress } from "../../../adapters/titlebar"
import { underCover } from "../../../ui/cover"
import { copyJson, refuseFor } from "../model/json-rpc"
import { openAsk } from "../model/open-ask"
import { sandboxMethods } from "../model/sandbox-methods"
import { proxyFrameSandbox } from "../adapters/dom/sandbox-origin"
import { guardFrameFocus, type FrameFocusGuard } from "../adapters/dom/frame-focus"
import type { SandboxOrigin } from "../application/ports"
import type { ChordEvent } from "../../../model/keyboard"
import type { ViewOpens } from "../../../model/view-opens"

export const pageOpenLink = "ui/open-link"
export const pageOpen = pageMessages.open
export const pageSaveFile = "ui/save-file"
export const pagePressed = "ui/pressed"
export const pageTitlebar = "ui/titlebar"
export const titlebarTaken = "nessa/titlebar-taken"
export const pageActivated = "ui/activated"
export const pageFocused = "ui/focused"
export const pageKey = "ui/key"
export const keyboardReturned = "nessa/keyboard-returned"
export const hostContextNotification = pageMessages.hostContext
export const pageCall = pageMessages.call
export const pagePick = pageMessages.pick
export const pageLive = pageMessages.live
export const pageForget = pageMessages.forget
export const pageListening = pageMessages.ready
export const pageFollowHeard = pageMessages.followHeard

export interface HeardCall {
  readonly id: unknown
  readonly method: unknown
  readonly params: unknown
  readonly atLeastMs?: number
}

function isWait(value: unknown): value is number | undefined {
  return (
    value === undefined ||
    (typeof value === "number" &&
      Number.isInteger(value) &&
      value > 0 &&
      value <= longestTimerMs)
  )
}

export interface FrameBridgeLink {
  opened(post: (message: unknown) => void): void
  listening(): void
  pressed(): void
  heard(call: HeardCall): void
  forgotten(id: unknown): void
  followHeard(): void
  live(said: unknown): void
  attended(): void
  open(id: unknown, reference: unknown, show: () => string | undefined): void
  pick(id: unknown, params: unknown): void
  left(): void
}

export function heardCall(data: unknown): HeardCall {
  const message = data as { id?: unknown; params?: unknown }
  const asked = message.params as
    { method?: unknown; params?: unknown; atLeastMs?: unknown } | undefined
  if (!asked || typeof asked !== "object" || !isWait(asked.atLeastMs)) {
    return { id: message.id, method: undefined, params: undefined }
  }
  const params = asked.params === undefined ? {} : copyJson(asked.params)
  return {
    id: message.id,
    method: params === undefined ? undefined : asked.method,
    params,
    ...(asked.atLeastMs === undefined ? {} : { atLeastMs: asked.atLeastMs }),
  }
}

const MAX_EXPORT_BYTES = 2 * 1024 * 1024
const SAFE_EXPORT_MIMES: ReadonlySet<string> = new Set([
  "text/csv",
  "text/markdown",
  "text/plain",
  "application/json",
])

export interface ExportableFile {
  readonly filename: string
  readonly mime: string
  readonly content: string
}

export function exportableFile(params: unknown): ExportableFile | undefined {
  if (!params || typeof params !== "object") return undefined
  const raw = params as { filename?: unknown; mime?: unknown; content?: unknown }
  if (
    typeof raw.filename !== "string" ||
    typeof raw.mime !== "string" ||
    typeof raw.content !== "string"
  ) {
    return undefined
  }
  const filename = raw.filename.trim()
  if (
    !filename ||
    filename.length > 128 ||
    /[\\/\0]/.test(filename) ||
    filename === "." ||
    filename === ".."
  ) {
    return undefined
  }
  const baseMime = (raw.mime.split(";")[0] ?? "").trim().toLowerCase()
  if (!SAFE_EXPORT_MIMES.has(baseMime)) return undefined
  if (new TextEncoder().encode(raw.content).byteLength > MAX_EXPORT_BYTES) {
    return undefined
  }
  return { filename, mime: `${baseMime};charset=utf-8`, content: raw.content }
}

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
  "--nessa-font-mono",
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
},true);
})()</script>`

function pressScript(proof: string): string {
  return `<script>(function(){
document.currentScript.remove();
var host=parent,proof=${JSON.stringify(proof)},field=null;
window.addEventListener("focusin",function(event){field=event.target},true);
window.addEventListener("message",function(event){
if(event.source!==host||!event.data)return;
if(event.data.method==="${titlebarTaken}"){event.stopImmediatePropagation();getSelection().removeAllRanges();return}
if(event.data.method!=="${keyboardReturned}")return;
event.stopImmediatePropagation();
window.focus();
if(field&&field.isConnected)field.focus({preventScroll:true})
},true);
window.addEventListener("pointerdown",function(event){
field=null;
if(event.isTrusted)host.postMessage({jsonrpc:"2.0",method:"${pagePressed}",params:{proof:proof}},"*")
},true);
var pressing=false,call=Reflect.apply,matches=Element.prototype.matches,path=Event.prototype.composedPath,styleOf=getComputedStyle,left=Object.getOwnPropertyDescriptor(MouseEvent.prototype,"clientX").get,top=Object.getOwnPropertyDescriptor(MouseEvent.prototype,"clientY").get;
function titlebar(said){host.postMessage({jsonrpc:"2.0",method:"${pageTitlebar}",params:{proof:proof,said:said}},"*")}
function at(event){return{x:call(left,event,[]),y:call(top,event,[])}}
window.addEventListener("mousedown",function(event){
pressing=event.isTrusted&&event.button===0;
if(!pressing)return;
var root=document.documentElement,under=call(path,event,[]).filter(function(each){return each.nodeType===1});
titlebar({type:"press",at:at(event),clicks:event.detail,control:under.some(function(each){return call(matches,each,[${JSON.stringify(holdsItsPress)}])}),scrollEnds:under.filter(function(each){return each===root?root.scrollHeight>innerHeight:each.scrollHeight>each.clientHeight&&/auto|scroll/.test(styleOf(each).overflowY)}).map(function(each){return each===root?innerWidth:each.getBoundingClientRect().right})})
},true);
window.addEventListener("mousemove",function(event){
if(!pressing||!event.isTrusted)return;
pressing=(event.buttons&1)===1;
titlebar({type:"move",at:at(event),held:pressing})
},true);
window.addEventListener("mouseup",function(event){
if(pressing&&event.isTrusted)titlebar({type:"release",at:at(event)});
pressing=false
},true);
window.addEventListener("keydown",function(event){
if(event.isTrusted&&!event.repeat&&(event.key==="Enter"||event.key===" "))host.postMessage({jsonrpc:"2.0",method:"${pageActivated}",params:{proof:proof}},"*")
},true);
window.addEventListener("focus",function(){
host.postMessage({jsonrpc:"2.0",method:"${pageFocused}"},"*")
})
})()</script>`
}

function keyScript(key: ChordEvent, proof: string): string {
  return `<script>(function(){
document.currentScript.remove();
var host=parent,key=${JSON.stringify(key)},read=Reflect.apply,parts=Object.keys(key).map(function(name){return{is:key[name],get:Object.getOwnPropertyDescriptor(KeyboardEvent.prototype,name).get}}),proof=${JSON.stringify(proof)};
window.addEventListener("keydown",function(event){
for(var at=0;at<parts.length;at+=1)if(read(parts[at].get,event,[])!==parts[at].is)return;
event.preventDefault();
event.stopImmediatePropagation();
if(event.isTrusted&&!event.repeat)host.postMessage({jsonrpc:"2.0",method:"${pageKey}",params:{proof:proof}},"*")
},true)
})()</script>`
}

function sanitizeCssValue(value: string): string {
  return value.replace(/[<>};]/g, "").trim()
}

const seeThrough = /^$|^transparent$|^rgba\(|\//

function standsOn(element: Element): string | undefined {
  const view = element.ownerDocument.defaultView
  for (let at: Element | null = element; at && view; at = at.parentElement) {
    const color = view.getComputedStyle(at).backgroundColor
    if (!seeThrough.test(color)) return color
  }
  return undefined
}

export function readNessaHostTheme(doc: Document, frame?: Element): PageHostContext {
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
  const ground = frame && standsOn(frame)
  if (ground) tokens["--background"] = sanitizeCssValue(ground)
  if (frame) tokens["--nessa-page-ground"] = "transparent"
  return { theme, tokens }
}

function clientScript(script: string): string {
  return `<script>document.currentScript.remove();${script.replace(/<(?=\/script|!--)/gi, "\\x3C")}</script>`
}

export function sandboxedDocument(
  html: string,
  hostTheme?: PageHostContext,
  host?: { readonly proof: string; readonly key?: ChordEvent },
  client?: string,
  fonts?: string,
): string {
  const tokens = hostTheme
    ? `<style id="${pageTokensStyleId}">${pageTokensCss(hostTheme)}</style>`
    : ""
  const faces = fonts === undefined ? "" : `<style>${fonts}</style>`
  const presses = host ? pressScript(host.proof) : ""
  const keys = host?.key ? keyScript(host.key, host.proof) : ""
  const nessa = client === undefined ? "" : clientScript(client)
  return appDocument(
    tokens + faces + linkScript + presses + keys + nessa + html,
    noNetwork,
  )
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

function titlebarPress(params: unknown): FramePress | undefined {
  const said = (params as { said?: unknown } | undefined)?.said as
    Record<string, unknown> | undefined
  if (!said || typeof said !== "object") return undefined
  const { x, y } = (said.at ?? {}) as { x?: unknown; y?: unknown }
  if (typeof x !== "number" || typeof y !== "number") return undefined
  const at = { x, y }
  switch (said.type) {
    case "press":
      return y >= 0 &&
        typeof said.clicks === "number" &&
        typeof said.control === "boolean" &&
        Array.isArray(said.scrollEnds) &&
        said.scrollEnds.every((end) => typeof end === "number")
        ? {
            type: "press",
            at,
            clicks: said.clicks,
            control: said.control,
            scrollEnds: said.scrollEnds,
          }
        : undefined
    case "move":
      return typeof said.held === "boolean"
        ? { type: "move", at, held: said.held }
        : undefined
    case "release":
      return { type: "release", at }
    default:
      return undefined
  }
}

export function SandboxedDocumentFrame({
  html,
  title,
  sandbox,
  className = "artifact-frame",
  injectHostTokens = false,
  onOpenLink,
  onOpen,
  openPass,
  onSaveFile,
  onPressed,
  onKeepsTakingKeys,
  hostKey,
  onHostKey,
  onReady,
  onTimeout,
  onCrashed,
  bridge,
  client,
  fonts,
  dataAttributes,
}: {
  html: string
  title: string
  sandbox: SandboxOrigin
  className?: string
  injectHostTokens?: boolean
  onOpenLink?: (url: string) => void
  onOpen?: (reference: unknown, opens: ViewOpens | undefined) => string | undefined
  openPass?: () => object | undefined
  onSaveFile?: (file: ExportableFile) => void
  onPressed?: () => void
  onKeepsTakingKeys?: () => void
  hostKey?: ChordEvent
  onHostKey?: () => void
  onReady?: () => void
  onTimeout?: () => void
  onCrashed?: () => void
  bridge?: FrameBridgeLink
  client?: string
  fonts?: string
  dataAttributes?: Readonly<Record<string, string>>
}) {
  const frame = useRef<HTMLIFrameElement>(null)
  const [remounts, setRemounts] = useState(0)
  const ready = useRef(false)
  const injectRef = useRef(injectHostTokens)
  injectRef.current = injectHostTokens
  const hostKeyRef = useRef(hostKey)
  hostKeyRef.current = hostKey
  const clientRef = useRef(client)
  clientRef.current = client
  const fontsRef = useRef(fonts)
  fontsRef.current = fonts
  const callbacks = useRef({
    onOpenLink,
    onOpen,
    openPass,
    onSaveFile,
    onPressed,
    onKeepsTakingKeys,
    onHostKey,
    onReady,
    onTimeout,
    onCrashed,
    bridge,
  })
  callbacks.current = {
    onOpenLink,
    onOpen,
    openPass,
    onSaveFile,
    onPressed,
    onKeepsTakingKeys,
    onHostKey,
    onReady,
    onTimeout,
    onCrashed,
    bridge,
  }
  const poster = useRef<((message: unknown) => void) | undefined>(undefined)
  const guard = useRef<FrameFocusGuard | undefined>(undefined)
  const guarded = onPressed !== undefined
  useEffect(() => {
    if (!guarded || !frame.current) return
    const made = guardFrameFocus(frame.current, {
      held: () => callbacks.current.onPressed?.(),
      returned: () =>
        poster.current?.({ jsonrpc: "2.0", method: keyboardReturned, params: {} }),
      keepsTaking: () => callbacks.current.onKeepsTakingKeys?.(),
    })
    guard.current = made
    return () => {
      guard.current = undefined
      made.end()
    }
  }, [guarded, sandbox, html, remounts])

  const listening = useRef(false)

  useEffect(() => {
    if (!poster.current) return
    bridge?.opened(poster.current)
    if (listening.current) bridge?.listening()
  }, [bridge])

  useEffect(() => {
    const element = frame.current
    const view = element?.ownerDocument.defaultView
    if (!element || !view) return
    ready.current = false
    let proof = crypto.randomUUID()
    const proven = (params: unknown) =>
      (params as { proof?: unknown } | undefined)?.proof === proof
    const documentLeft = () => {
      if (!poster.current) return
      poster.current = undefined
      listening.current = false
      callbacks.current.bridge?.left()
    }

    const deadline = view.setTimeout(() => {
      if (!ready.current) callbacks.current.onTimeout?.()
    }, PROXY_READY_TIMEOUT_MS)

    const hasKeyboard = () =>
      !underCover(element) &&
      (guard.current ? guard.current.holds() : view.document.activeElement === element)

    const inAnotherFrame = () => {
      const active = view.document.activeElement
      return active instanceof HTMLIFrameElement && active !== element
    }
    const passToOpen = () =>
      underCover(element) || inAnotherFrame() ? undefined : callbacks.current.openPass?.()

    const listener = (event: MessageEvent) => {
      if (event.source !== element.contentWindow || event.origin !== sandbox.origin)
        return
      const message = methodOf(event.data)
      if (!message) return
      if (message.method === sandboxMethods.proxyReady) {
        view.clearTimeout(deadline)
        ready.current = true
        proof = crypto.randomUUID()
        const hostTheme = injectRef.current
          ? readNessaHostTheme(element.ownerDocument, element)
          : undefined
        if (hostTheme) element.style.colorScheme = hostTheme.theme
        element.contentWindow?.postMessage(
          {
            jsonrpc: "2.0",
            method: sandboxMethods.resourceReady,
            params: {
              html: sandboxedDocument(
                html,
                hostTheme,
                { proof, key: hostKeyRef.current },
                clientRef.current,
                fontsRef.current,
              ),
              policy: cspPolicy(noNetwork),
              allow: "",
              ...(hostTheme ? { scheme: hostTheme.theme } : {}),
              checkWithin: 10_000,
            },
          },
          sandbox.origin,
        )
        documentLeft()
        const post = (answer: unknown) =>
          element.contentWindow?.postMessage(answer, sandbox.origin)
        poster.current = post
        callbacks.current.bridge?.opened(post)
        callbacks.current.onReady?.()
      } else if (message.method === sandboxMethods.appLeft) {
        ready.current = false
        documentLeft()
        if (callbacks.current.onCrashed) callbacks.current.onCrashed()
        else setRemounts((count) => count + 1)
      } else if (
        message.method === pageOpenLink &&
        view.document.activeElement === element
      ) {
        const url = openableLink((message.params as { url?: unknown } | undefined)?.url)
        if (url) callbacks.current.onOpenLink?.(url)
      } else if (message.method === pageOpen && poster.current) {
        const { id } = event.data as { id?: unknown }
        const { onOpen, bridge: link } = callbacks.current
        const asked = openAsk(message.params)
        const pass = passToOpen()
        const refused =
          !onOpen || !link
            ? "unavailable"
            : !hasKeyboard() && pass === undefined
              ? "not_focused"
              : asked === undefined
                ? "invalid_request"
                : undefined
        if (refused === undefined && asked)
          link?.open(id, asked.reference, () =>
            hasKeyboard() || (pass !== undefined && passToOpen() === pass)
              ? callbacks.current.onOpen?.(asked.reference, asked.opens)
              : "not_focused",
          )
        else if (refused && (typeof id === "string" || typeof id === "number"))
          poster.current(refuseFor(id, refused, { applied: "no" }))
      } else if (
        message.method === pageSaveFile &&
        view.document.activeElement === element
      ) {
        const file = exportableFile(message.params)
        if (file) callbacks.current.onSaveFile?.(file)
      } else if (message.method === pagePressed) {
        if (!proven(message.params)) return
        guard.current?.pressed()
        callbacks.current.bridge?.pressed()
      } else if (message.method === pageTitlebar) {
        const press = titlebarPress(message.params)
        if (
          press &&
          proven(message.params) &&
          !underCover(element) &&
          framePressed(element, press)
        )
          poster.current?.({ jsonrpc: "2.0", method: titlebarTaken, params: {} })
      } else if (message.method === pageActivated) {
        if (proven(message.params)) callbacks.current.bridge?.pressed()
      } else if (message.method === pageFocused) {
        guard.current?.focused(event.timeStamp)
        callbacks.current.bridge?.attended()
      } else if (message.method === pageKey) {
        if (hasKeyboard() && proven(message.params)) callbacks.current.onHostKey?.()
      } else if (message.method === pageListening && poster.current) {
        listening.current = true
        callbacks.current.bridge?.listening()
      } else if (message.method === pageCall && poster.current) {
        callbacks.current.bridge?.heard(heardCall(event.data))
      } else if (message.method === pagePick && poster.current) {
        const { id } = event.data as { id?: unknown }
        const { bridge: link } = callbacks.current
        if (link && hasKeyboard()) link.pick(id, copyJson(message.params))
        else if (typeof id === "string" || typeof id === "number")
          poster.current(
            refuseFor(id, link ? "not_focused" : "unavailable", { applied: "no" }),
          )
      } else if (message.method === pageFollowHeard && poster.current) {
        callbacks.current.bridge?.followHeard()
      } else if (message.method === pageLive && poster.current) {
        callbacks.current.bridge?.live(message.params)
      } else if (message.method === pageForget && poster.current) {
        callbacks.current.bridge?.forgotten(
          (message.params as { id?: unknown } | undefined)?.id,
        )
      }
    }

    view.addEventListener("message", listener)

    return () => {
      view.clearTimeout(deadline)
      view.removeEventListener("message", listener)
      documentLeft()
    }
  }, [sandbox, html, remounts])

  useEffect(() => {
    if (!injectHostTokens || typeof MutationObserver === "undefined") return
    const element = frame.current
    if (!element) return
    const doc = element.ownerDocument
    const sendHostContext = () => {
      if (!ready.current) return
      const next = readNessaHostTheme(doc, element)
      element.style.colorScheme = next.theme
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
