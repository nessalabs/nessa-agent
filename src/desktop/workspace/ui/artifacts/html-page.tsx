import {
  openableLink,
  pageOpenLink,
  sandboxedDocument,
  SandboxedDocumentFrame,
} from "../../../widgets/app/ui/sandboxed-document-frame"
import type { SandboxOrigin } from "../../../widgets/app/application/ports"

export { openableLink, pageOpenLink }

export function pageDocument(html: string): string {
  return sandboxedDocument(html)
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
  if (!sandbox)
    return (
      <p className="artifact-pane-note" data-artifact-page-unavailable="">
        Pages cannot be shown in this window.
      </p>
    )
  return (
    <SandboxedDocumentFrame
      html={text}
      title={title}
      sandbox={sandbox}
      className="artifact-frame"
      onOpenLink={onOpenLink}
      dataAttributes={{ "data-artifact-frame": "", "data-artifact-page": "" }}
    />
  )
}
