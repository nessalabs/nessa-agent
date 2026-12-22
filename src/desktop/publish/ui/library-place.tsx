import {
  useContext,
  useEffect,
  useState,
  type ComponentProps,
  type ReactNode,
} from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { lazySurface } from "../../lazy/lazy-surface"
import { LibraryHost } from "../../library/library-host"
import type { LibraryOpening } from "../../library/open-library"
import type { PageSettings } from "./page-settings"

const pageSettings = lazySurface<ComponentProps<typeof PageSettings>>(
  "Page settings",
  () => import("./page-settings").then((module) => ({ default: module.PageSettings })),
)

function useOpening(): LibraryOpening | undefined {
  const sidebar = useSidebarView()
  const { opening, openingTaken } = useContext(LibraryHost)
  const [taken, setTaken] = useState(opening)
  useEffect(() => {
    if (!opening) return
    setTaken(opening)
    if (opening.page !== undefined) openingTaken()
  }, [opening, openingTaken])
  return sidebar?.state.library ?? opening ?? taken
}

export function LibraryPlace({ children }: { children: ReactNode }) {
  const sidebar = useSidebarView()
  const { shown } = useContext(LibraryHost)
  const { page, ...at } = useOpening() ?? {}
  if (page !== undefined && !shown) return null
  return sidebar && page !== undefined ? (
    <pageSettings.Surface
      pageId={page}
      onArtifacts={() =>
        sidebar.dispatch({ type: "showLibrary", at: { tab: "artifacts" } })
      }
      onBack={() => sidebar.dispatch({ type: "showLibrary", at })}
    />
  ) : (
    children
  )
}
