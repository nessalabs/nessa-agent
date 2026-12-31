import type { ChatTabItem } from "@nessa-ui/react/chat-tabs"
import { KeptPageView, type KeptPage } from "../../conversation"
import { keptTabId } from "../application/messages-tab"

const letters = new Intl.Segmenter(undefined, { granularity: "grapheme" })

function Letter({ title }: { title: string }) {
  const [first] = letters.segment(title.trim())
  return (
    <span aria-hidden="true" className="nessa-kept-page-letter">
      {first?.segment.toLocaleUpperCase()}
    </span>
  )
}

export const keptPageItem = (
  { artifactId, title }: KeptPage,
  refused: string | undefined,
): ChatTabItem => ({
  id: keptTabId(artifactId),
  title: refused ? `${title}. ${refused}` : title,
  kind: "file",
  closeable: true,
  icon: <Letter title={title} />,
})

export function KeptPageTab({ page }: { page: KeptPage }) {
  return (
    <div
      className="nessa-kept-page-tab"
      role="tabpanel"
      id={`chat-tab-panel-${keptTabId(page.artifactId)}`}
      aria-label={page.title}
    >
      <KeptPageView key={`${page.artifactId}:${page.digest}`} page={page} />
    </div>
  )
}
