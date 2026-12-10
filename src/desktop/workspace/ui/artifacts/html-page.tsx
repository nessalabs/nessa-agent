import { useEffect, useRef, useState } from "react"
import { appDocument, cspPolicy } from "../../../widgets/app/model/csp"
import { sandboxMethods } from "../../../widgets/app/model/sandbox-methods"
import { proxyFrameSandbox } from "../../../widgets/app/adapters/dom/sandbox-origin"
import type { SandboxOrigin } from "../../../widgets/app/application/ports"

export const pageOpenLink = "ui/open-link"

const noNetwork = { connect: [], resource: [], baseUri: [] } as const

const linkScript = `<script>(function(){
document.addEventListener("click",function(event){
var link=event.target&&event.target.closest?event.target.closest("a[href]"):null;
if(!link)return;event.preventDefault();
var url;try{url=new URL(link.getAttribute("href"),"https://page.invalid/")}catch(e){return}
if(url.protocol!=="https:"&&url.protocol!=="http:"&&url.protocol!=="mailto:")return;
if(url.host==="page.invalid")return;
parent.postMessage({jsonrpc:"2.0",method:"${pageOpenLink}",params:{url:url.href}},"*")
},true)})()</script>`

export function pageDocument(html: string): string {
  return appDocument(linkScript + html, noNetwork)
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

export function HtmlPage({
  text,
  title,
  sandbox,
  onOpenLink,
}: {
  text: string
  title: string
  sandbox: SandboxOrigin | undefined
  onOpenLink: (url: string) => void
}) {
  const frame = useRef<HTMLIFrameElement>(null)
  const [left, setLeft] = useState(0)
  const opener = useRef(onOpenLink)
  opener.current = onOpenLink
  useEffect(() => {
    const element = frame.current
    const view = element?.ownerDocument.defaultView
    if (!element || !view || !sandbox) return
    const listener = (event: MessageEvent) => {
      if (event.source !== element.contentWindow || event.origin !== sandbox.origin)
        return
      const message = methodOf(event.data)
      if (!message) return
      if (message.method === sandboxMethods.proxyReady)
        element.contentWindow?.postMessage(
          {
            jsonrpc: "2.0",
            method: sandboxMethods.resourceReady,
            params: {
              html: pageDocument(text),
              policy: cspPolicy(noNetwork),
              allow: "",
              checkWithin: 10_000,
            },
          },
          sandbox.origin,
        )
      else if (message.method === sandboxMethods.appLeft) setLeft((count) => count + 1)
      else if (
        message.method === pageOpenLink &&
        view.document.activeElement === element
      ) {
        const url = openableLink((message.params as { url?: unknown } | undefined)?.url)
        if (url) opener.current(url)
      }
    }
    view.addEventListener("message", listener)
    return () => view.removeEventListener("message", listener)
  }, [sandbox, text, left])
  if (!sandbox)
    return (
      <p className="artifact-pane-note" data-artifact-page-unavailable="">
        Pages cannot be shown in this window.
      </p>
    )
  return (
    <iframe
      key={left}
      ref={frame}
      className="artifact-frame"
      data-artifact-frame=""
      title={title}
      src={sandbox.url}
      sandbox={proxyFrameSandbox}
      referrerPolicy="no-referrer"
      data-artifact-page=""
    />
  )
}
