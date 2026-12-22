import { useEffect, useState } from "react"
import { ArrowUpRight, Check, Copy } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { useClipboardWrite } from "../../../conversation"
import { hasNativeHost } from "../../../host"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import "./publish.css"

const openPage = openInBrowser(hasNativeHost())
const shownFor = 1_600
type Copied = "no" | "yes" | "failed"
const said: Readonly<Record<Copied, string>> = {
  no: "Copy link",
  yes: "Copied",
  failed: "Not copied",
}

export function linkText(url: string): string {
  return url.replace(/^https:\/\//, "")
}

export function LinkAddress({ url }: { url: string }) {
  const text = linkText(url)
  const at = text.indexOf("#")
  if (at < 0) return <span className="publish-link-address">{text}</span>
  return (
    <span className="publish-link-address publish-link-private" title={text}>
      <span>{text.slice(0, at)}</span>
      <b>{text.slice(at)}</b>
    </span>
  )
}

export function LinkRow({
  url,
  mayOpen = true,
  onOpen = openPage,
}: {
  url: string
  mayOpen?: boolean
  onOpen?: (url: string) => void
}) {
  const write = useClipboardWrite()
  const [copied, setCopied] = useState<Copied>("no")
  useEffect(() => {
    if (copied === "no") return
    const timer = window.setTimeout(() => setCopied("no"), shownFor)
    return () => window.clearTimeout(timer)
  }, [copied])
  return (
    <div className="publish-field">
      <LinkAddress url={url} />
      {mayOpen ? (
        <Button
          variant="ghost"
          size="icon-sm"
          label="Open in browser"
          onClick={() => onOpen(url)}
        >
          <ArrowUpRight />
        </Button>
      ) : null}
      {write ? (
        <Button
          variant="inverse"
          size="28"
          className="publish-copy"
          onClick={() =>
            void write(url).then(
              () => setCopied("yes"),
              () => setCopied("failed"),
            )
          }
        >
          {copied === "yes" ? <Check /> : <Copy />}
          <span aria-live="polite">{said[copied]}</span>
        </Button>
      ) : null}
    </div>
  )
}
