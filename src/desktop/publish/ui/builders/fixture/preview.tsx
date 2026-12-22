import { createRoot } from "react-dom/client"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../styles.css"

import { CloudRefused } from "../../../../cloud/model/refusal"
import { CopyPage, PageClash } from ".."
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
const answer = answers[query.get("answer") ?? ""]

const root = document.getElementById("root")
if (!root) throw new Error("The page has no root")
createRoot(root).render(
  <Scene cloud={cloud} {...(answer ? { change: answer } : {})}>
    {(page) =>
      query.get("dialog") === "copy" ? (
        <CopyPage
          {...(query.has("link") ? { url: link } : {})}
          onClose={nothing}
          onOpen={nothing}
        />
      ) : (
        <PageClash page={page} onClose={nothing} onSettled={nothing} />
      )
    }
  </Scene>,
)
