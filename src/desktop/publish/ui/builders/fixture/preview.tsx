import type { ReactNode } from "react"
import { createRoot } from "react-dom/client"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../styles.css"

import { CloudRefused } from "../../../../cloud/model/refusal"
import { CopyPage, DraftBar, PageBuilders, PageClash } from ".."
import type { PublishedPage } from "../../../model/page"
import { Scene, type SourceChange } from "./scene"

const nothing = () => {}
const never = () => new Promise<never>(() => {})
const link = "https://sprint-board-sam.nessa.page"

const query = new URLSearchParams(location.search)
const cloud = query.get("cloud") ?? "build-merge"

const answers: Record<string, SourceChange> = {
  lost: () => ({
    change: async () => {
      throw new CloudRefused({ kind: "unanswered" })
    },
  }),
  waiting: () => ({ bring: never }),
}
const named = <T,>(table: Record<string, T>, name: string | null): T | undefined =>
  name !== null && Object.hasOwn(table, name) ? table[name] : undefined

const answer = named(answers, query.get("answer"))

const changes = (page: PublishedPage) => (
  <PageClash page={page} onClose={nothing} onSettled={nothing} />
)
const screens: Record<string, (page: PublishedPage) => ReactNode> = {
  builders: (page) => (
    <main className="publish-page" style={{ maxWidth: 640, padding: 24 }}>
      <PageBuilders
        page={page}
        onMerge={nothing}
        onOpenLink={nothing}
        onOpenArtifact={nothing}
      />
    </main>
  ),
  draft: (page) => <DraftBar page={page} onMerge={nothing} />,
  copy: () => (
    <CopyPage
      {...(query.has("link") ? { url: link } : {})}
      onClose={nothing}
      onOpen={nothing}
    />
  ),
}

const root = document.getElementById("root")
if (!root) throw new Error("The page has no root")
createRoot(root).render(
  <Scene cloud={cloud} {...(answer ? { change: answer } : {})}>
    {named(screens, query.get("view")) ?? changes}
  </Scene>,
)
