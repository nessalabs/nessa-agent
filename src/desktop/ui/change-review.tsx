import { useLayoutEffect, useState, type ReactNode } from "react"
import { ChangesView, type ChangesViewProps } from "@nessa-ui/react/change-review"
import { FocusView, type FocusViewSideChat } from "@nessa-ui/react/focus-view"

type Frame = {
  onClose: () => void
  title?: string
  source?: "provider"
  sidebarHidden: boolean
  onSidebarHiddenChange: (hidden: boolean) => void
  hideEmptyControls?: boolean
  loading?: ReactNode
  sideChat?: FocusViewSideChat
  container?: HTMLElement | null
}

const narrow = 960

export function useReviewSidebar() {
  return useState(() => window.innerWidth < narrow)
}

export function ChangeReview({
  frame,
  children,
  ...changes
}: Omit<ChangesViewProps, "children"> & {
  frame: Frame
  children?: (main: ReactNode) => ReactNode
}) {
  useLayoutEffect(() => {
    const page = document.documentElement
    page.dataset.covered = ""
    return () => {
      delete page.dataset.covered
    }
  }, [])
  const empty = changes.files.length === 0
  const controls = !empty || !frame.hideEmptyControls
  const awaited = empty && frame.loading !== undefined
  return (
    <ChangesView {...changes}>
      {({ toolbar, sidebar, main }) => (
        <FocusView
          container={frame.container}
          open
          onOpenChange={(open) => {
            if (!open) frame.onClose()
          }}
          title={frame.title ?? "Changes"}
          data-changes-view={frame.source ?? ""}
          data-changes-mode={changes.mode}
          sidebar={
            awaited || (controls && sidebar !== null)
              ? {
                  content: controls ? sidebar : null,
                  label: "Changed files",
                  width: "21rem",
                  available: true,
                  hidden: frame.sidebarHidden,
                  onHiddenChange: frame.onSidebarHiddenChange,
                }
              : undefined
          }
          sideChat={frame.sideChat}
          toolbar={controls ? toolbar : frame.loading}
        >
          {children ? children(main) : main}
        </FocusView>
      )}
    </ChangesView>
  )
}
