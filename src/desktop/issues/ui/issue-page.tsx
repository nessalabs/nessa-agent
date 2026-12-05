import type { KeyboardEvent, ReactNode, Ref } from "react"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectProjectCopy, type IssuesState } from "../adapters/store/issues-store"

export interface IssuePageSteps {
  readonly at: number
  readonly total: number
  readonly step: (by: number) => void
}

export function IssuePage({
  crumb,
  backLabel,
  number,
  mark,
  onBack,
  steps,
  notice,
  pageRef,
  onKeyDown,
  children,
}: {
  crumb: string
  backLabel: string
  number: number | undefined
  mark?: ReactNode
  onBack: () => void
  steps?: IssuePageSteps
  notice?: ReactNode
  pageRef?: Ref<HTMLDivElement>
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void
  children: ReactNode
}) {
  return (
    <div
      className="issues-view"
      data-showing="page"
      ref={pageRef}
      tabIndex={onKeyDown ? -1 : undefined}
      onKeyDown={onKeyDown}
    >
      <div className="issues-bar issues-page-bar">
        <Button
          variant="plain"
          size="icon-sm"
          aria-label={backLabel}
          className="issues-back-button"
          onClick={onBack}
        >
          <DesktopIcon name="chevronLeft" />
        </Button>
        <nav className="issues-crumb" aria-label="Where you are">
          <button type="button" onClick={onBack}>
            {crumb}
          </button>
          <span aria-hidden="true">/</span>
          <span className="issues-crumb-current">#{number ?? ""}</span>
        </nav>
        {mark}
        <span className="issues-spacer" />
        {steps ? (
          <>
            {steps.at >= 0 ? (
              <span className="issues-position">
                {steps.at + 1} / {steps.total}
              </span>
            ) : null}
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="Previous task"
              disabled={steps.at <= 0}
              onClick={() => steps.step(-1)}
            >
              <DesktopIcon name="chevronUp" />
            </Button>
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="Next task"
              disabled={steps.at < 0 || steps.at >= steps.total - 1}
              onClick={() => steps.step(1)}
            >
              <DesktopIcon name="chevronDown" />
            </Button>
          </>
        ) : null}
      </div>
      {notice}
      <div className="issues-page">{children}</div>
    </div>
  )
}

export function useIssueNumber(
  project: string | null,
  issueId: string,
): number | undefined {
  return useWorkspaceSelector((state) => {
    if (project === null) return undefined
    const copy = selectProjectCopy(state as unknown as { issues: IssuesState }, project)
    return Object.hasOwn(copy.held, issueId) ? copy.held[issueId]?.number : undefined
  })
}
