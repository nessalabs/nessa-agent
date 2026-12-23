import type { Viewer } from "../../workspace/model/viewer"
import type { KeyboardEvent } from "react"
import type { OpenIssue } from "./open-issue"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import type { IssueStatusId } from "../model/board"
import type { FeedPhase } from "../model/issue-copy"
import { StatusRing } from "./issue-glyphs"
import { IssueDetail } from "./issue-detail"

export const phaseWords: Partial<Record<FeedPhase, string>> = {
  loading: "Loading…",
  down: "Reconnecting…",
  catchingUp: "Catching up…",
}

type Waits = { readonly phase: FeedPhase; readonly downBecause?: string }

export function tasksUnavailable({ phase, downBecause }: Waits): boolean {
  const code = phase === "down" || phase === "catchingUp" ? downBecause : undefined
  return code === "temporarily_unavailable" || code === "issues_unavailable"
}

export function waitingWords(copy: Waits): string | undefined {
  if (tasksUnavailable(copy))
    return "Tasks are unavailable on this gateway. Trying again…"
  return phaseWords[copy.phase]
}

export function typedOutsideAField(event: KeyboardEvent): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey) return false
  const target = event.target as HTMLElement
  return !target.closest("input, textarea, select, [contenteditable='true']")
}

export function pressedOnAControl(event: KeyboardEvent): boolean {
  const target = event.target as HTMLElement
  return target.closest("button, a[href], [role='button'], [role='tab']") !== null
}

export function NoRows({ query }: { query: string }) {
  return (
    <EmptyState
      title={query.trim() ? "Nothing matches" : "Nothing here"}
      description={query.trim() ? "Try fewer words." : "Tasks in this tab show up here."}
    />
  )
}

export function IssuePeek({
  project,
  issueId,
  shown,
  onClose,
  onOpenPage,
  onOpenThread,
  onOpenIssue,
  viewer,
  nameOf,
  away,
}: {
  project: string
  issueId: string
  shown?: { status: IssueStatusId; number: number }
  viewer?: Viewer
  nameOf?: (personId: string) => string
  away?: boolean
  onClose: () => void
  onOpenPage: () => void
  onOpenThread: (threadId: string) => void
  onOpenIssue: OpenIssue
}) {
  return (
    <Dialog
      open
      size="full"
      title="Task"
      className="issues-peek"
      overlayClassName="issues-peek-overlay"
      showCloseButton={false}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <div className="issues-peek-bar">
        {shown ? (
          <>
            <StatusRing status={shown.status} />
            <span className="issues-peek-number">#{shown.number}</span>
          </>
        ) : null}
        <span className="issues-spacer" />
        <Button
          variant="plain"
          size="28"
          onClick={() => {
            onClose()
            onOpenPage()
          }}
        >
          Open page
        </Button>
        <Button variant="plain" size="icon-sm" aria-label="Close" onClick={onClose}>
          <DesktopIcon name="close" />
        </Button>
      </div>
      <div
        className="issues-peek-body"
        onKeyDown={(event) => {
          if (
            event.key === " " &&
            typedOutsideAField(event) &&
            !pressedOnAControl(event)
          ) {
            event.preventDefault()
            onClose()
          }
        }}
      >
        <IssueDetail
          key={issueId}
          project={project}
          issueId={issueId}
          variant="peek"
          viewer={viewer}
          nameOf={nameOf}
          away={away}
          onOpenThread={onOpenThread}
          onOpenIssue={onOpenIssue}
        />
      </div>
    </Dialog>
  )
}
