import { useLayoutEffect, type ReactNode } from "react"
import { ChangesView, type ChangesViewProps } from "@nessa-ui/react/change-review"
import { FocusView, type FocusViewSideChat } from "@nessa-ui/react/focus-view"

type Frame = {
  onClose: () => void
  title?: string
  source?: "provider"
  sidebarHidden: boolean
  onSidebarHiddenChange: (hidden: boolean) => void
  hideEmptyControls?: boolean
  sideChat?: FocusViewSideChat
  container?: HTMLElement | null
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
  const controls = changes.files.length > 0 || !frame.hideEmptyControls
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
          sidebar={{
            content: controls ? sidebar : null,
            label: "Changed files",
            width: "21rem",
            available: controls && sidebar !== null,
            hidden: frame.sidebarHidden,
            onHiddenChange: frame.onSidebarHiddenChange,
          }}
          sideChat={frame.sideChat}
          toolbar={controls ? toolbar : undefined}
        >
          {children ? children(main) : main}
        </FocusView>
      )}
    </ChangesView>
  )
}
