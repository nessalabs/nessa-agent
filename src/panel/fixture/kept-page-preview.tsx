import { ChatTabs } from "@nessa-ui/react/chat-tabs"
import { useEffect, useState } from "react"
import { AgentPagesProvider, useKeptPages } from "../../conversation"
import { keptTabId } from "../application/messages-tab"
import { KeptPageTab, keptPageItem } from "../ui/kept-page-tab"
import { keptPage, pagesFor } from "./page-preview"

function KeptPanel({ resting }: { resting: boolean }) {
  const { pages } = useKeptPages()
  const page = pages.find((each) => each.artifactId === keptPage.artifactId)
  return (
    <div
      data-kept-page
      data-surface="translucent"
      style={{ height: "calc(100vh - 32px)" }}
      className="nessa-panel relative flex min-h-0 flex-col overflow-hidden rounded-[18px] border"
    >
      <div className="nessa-chrome shrink-0 px-2 pt-2 pb-1">
        <ChatTabs
          variant="dots"
          label="Conversations"
          tabs={[
            { id: "a", title: "Lisbon trip" },
            { id: "b", title: "Tempo" },
            ...pages.map((each) => keptPageItem(each, undefined)),
          ]}
          value={resting ? "a" : keptTabId(keptPage.artifactId)}
          onValueChange={() => undefined}
          onClose={() => undefined}
          onNew={() => undefined}
        />
      </div>
      <div className="nessa-transcript-region relative flex min-h-0 flex-1 flex-col">
        {page && !resting ? <KeptPageTab page={page} /> : null}
      </div>
    </div>
  )
}

export function KeptPagePreview({ name }: { name: string }) {
  const [pages] = useState(() =>
    pagesFor(name, [
      {
        ...keptPage,
        title:
          name === "long" ? "Tempo tapper for the Thursday rehearsals" : keptPage.title,
      },
    ]),
  )
  useEffect(() => {
    if (name === "not-closed") pages.kept?.drop(keptPage.artifactId)
  }, [name, pages])
  return (
    <AgentPagesProvider value={pages}>
      <KeptPanel resting={name === "resting"} />
    </AgentPagesProvider>
  )
}
