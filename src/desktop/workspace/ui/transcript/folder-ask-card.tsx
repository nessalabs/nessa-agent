import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatPlace } from "../../adapters/store/selectors"

const folderQuestion = lazySurface(
  "Question about a folder",
  () => import("./folder-question"),
)

export function FolderAskCard({ sessionId }: { sessionId: string }) {
  const ask = useWorkspaceSelector(
    (state) => selectChatPlace(state, sessionId)?.folderAsk,
  )
  if (!ask) return null
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <folderQuestion.Surface key={ask.askId} sessionId={sessionId} ask={ask} />
      </Suspense>
    </SurfaceBoundary>
  )
}
