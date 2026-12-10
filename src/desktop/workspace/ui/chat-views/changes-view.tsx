import { useEffect, useMemo, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ChangesView as ChangeReview } from "@nessa-ui/react/change-review"
import type { DiffFileText } from "@nessa-ui/react/diff-file"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { FocusView } from "@nessa-ui/react/focus-view"
import { StatusLabel } from "@nessa-ui/react/status-label"
import { useReviewMarks } from "../../../adapters/review-marks-storage"
import { setChangesMode } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import {
  reviewedPaths,
  reviewMark,
  shownGuide,
  shownText,
  type ChangeListing,
} from "../../model/changes"
import type { ChatView } from "../../model/chat-details"
import { parseQualifiedId } from "../../model/gateway-id"
import { atWork } from "../../model/transcript"
import { useChanges } from "../chrome/changes-source"
import type { ViewFrame } from "./view-frame"

type ChangesChatView = Extract<ChatView, { kind: "changes" }>

export const changesSidebarWidth = "21rem"

export function ChangesView({
  view,
  frame,
}: {
  view: ChangesChatView
  frame: ViewFrame
}) {
  const changes = useChanges(view.sessionId, { readOnOpen: true })
  useReadWhenTurnSettles(view.sessionId, changes?.refresh)
  const listing = changes?.state.listing ?? null
  const close = (open: boolean) => {
    if (!open) frame.onClose()
  }
  if (listing?.state === "ready" && changes)
    return (
      <Review
        view={view}
        frame={frame}
        listing={listing}
        state={changes.state}
        need={changes.need}
        retry={changes.refresh}
      />
    )
  return (
    <FocusView
      container={frame.container}
      open
      onOpenChange={close}
      title="Changes"
      data-changes-view=""
      sideChat={frame.sideChat}
    >
      <Unavailable
        listing={listing}
        failure={changes?.state.failure ?? null}
        retry={changes?.refresh}
      />
    </FocusView>
  )
}

function Review({
  view,
  frame,
  listing,
  state,
  need,
  retry,
}: {
  view: ChangesChatView
  frame: ViewFrame
  listing: Extract<ChangeListing, { state: "ready" }>
  state: NonNullable<ReturnType<typeof useChanges>>["state"]
  need: (paths: readonly string[]) => void
  retry: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const [layout, setLayout] = useState<"unified" | "split">("unified")
  const [marks, mark] = useReviewMarks()
  const gateway = parseQualifiedId(view.sessionId).gatewayId
  const guide = shownGuide(state)
  const texts = useMemo(() => {
    const shown = new Map<string, DiffFileText>()
    for (const file of listing.files) {
      const each = shownText(state, file)
      if (!each) continue
      shown.set(
        file.path,
        each.state === "error"
          ? { state: "error", message: each.message, ...(each.retry ? { retry } : {}) }
          : each,
      )
    }
    return shown
  }, [state, listing.files, retry])
  const reviewed = useMemo(
    () => reviewedPaths(marks, gateway, listing),
    [marks, gateway, listing],
  )
  const byPath = useMemo(
    () => new Map(listing.files.map((file) => [file.path, file])),
    [listing.files],
  )
  return (
    <ChangeReview
      repository={listing.repository}
      totals={listing.totals}
      files={listing.files}
      guide={guide?.guide ?? null}
      guideStale={guide ? !guide.current : false}
      truncated={listing.truncated}
      texts={texts}
      onNeedTexts={need}
      reviewed={reviewed}
      onReviewedChange={(path, on) => {
        const file = byPath.get(path)
        if (file) mark(reviewMark(gateway, listing.root, file), on)
      }}
      mode={view.mode}
      onModeChange={(mode) => dispatch(setChangesMode({ mode }))}
      layout={layout}
      onLayoutChange={setLayout}
    >
      {({ toolbar, sidebar, main }) => (
        <FocusView
          container={frame.container}
          open
          onOpenChange={(open) => {
            if (!open) frame.onClose()
          }}
          title="Changes"
          data-changes-view=""
          data-changes-mode={view.mode}
          sidebar={{
            content: sidebar,
            label: "Changed files",
            width: changesSidebarWidth,
            available: sidebar !== null,
            hidden: frame.sidebarHidden,
            onHiddenChange: frame.onSidebarHiddenChange,
          }}
          sideChat={frame.sideChat}
          toolbar={toolbar}
        >
          {state.failure ? (
            <div className="flex h-full min-h-0 flex-col">
              <div
                data-changes-failure=""
                className="flex shrink-0 items-center gap-3 px-5 py-2"
              >
                <StatusLabel tone="bad">{state.failure}</StatusLabel>
                <Button variant="outline" size="sm" onClick={retry}>
                  Try again
                </Button>
              </div>
              <div className="min-h-0 flex-1">{main}</div>
            </div>
          ) : (
            main
          )}
        </FocusView>
      )}
    </ChangeReview>
  )
}

function Unavailable({
  listing,
  failure,
  retry,
}: {
  listing: ChangeListing | null
  failure: string | null
  retry: (() => void) | undefined
}) {
  if (failure && !listing)
    return (
      <EmptyState
        data-changes-unavailable="failed"
        title="The change could not be read"
        description={failure}
        action={
          retry ? (
            <Button variant="outline" size="sm" onClick={retry}>
              Try again
            </Button>
          ) : undefined
        }
      />
    )
  if (!listing) return null
  const words = {
    ready: null,
    notRepository: "This chat's folder is not in a git repository.",
    elsewhere: "This chat's folder is on another computer.",
    folderMissing: "This chat's folder no longer exists.",
  }[listing.state]
  return words ? (
    <EmptyState
      data-changes-unavailable={listing.state}
      title="No changes to show"
      description={words}
    />
  ) : null
}

function useReadWhenTurnSettles(sessionId: string, refresh: (() => void) | undefined) {
  const working = useWorkspaceSelector((state) =>
    atWork(selectTranscript(state, sessionId)),
  )
  const was = useRef(working)
  useEffect(() => {
    if (was.current && !working) refresh?.()
    was.current = working
  }, [working, refresh])
}
