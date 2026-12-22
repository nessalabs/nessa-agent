import { useEffect, useState } from "react"
import { ArrowUpRight, Check, Copy } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { useClipboardWrite } from "../../../conversation"
import { hasNativeHost } from "../../../host"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { LinkAddress } from "./link-address"
import "./publish.css"

const shownFor = 1_600
type Copied = "no" | "yes" | "failed"
const said: Readonly<Record<Copied, string>> = {
  no: "Copy link",
  yes: "Copied",
  failed: "Not copied",
}

export function LinkRow({
  url,
  mayOpen = true,
  onOpen = openInBrowser(hasNativeHost()),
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
