import { Suspense, useCallback, useState } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import type { LinkLanding } from "../../adapters/store/link-commands"
import { selectLinkPreview } from "../../adapters/store/selectors"
import { workspaceActions } from "../../adapters/store/slice"

export const linkPreviewSurface = lazySurface(
  "Link preview",
  () => import("./link-preview"),
)

export function LinkPreviewHost({ landing }: { landing: LinkLanding }) {
  const preview = useWorkspaceSelector(selectLinkPreview)
  const dispatch = useWorkspaceDispatch()
  const [home, setHome] = useState<HTMLElement | null>(null)
  const marker = useCallback((element: HTMLSpanElement | null) => {
    const pane = element?.closest<HTMLElement>("[data-surface]") ?? null
    setHome(pane?.parentElement?.closest<HTMLElement>("[data-surface]") ?? pane)
  }, [])
  if (!preview) return <span ref={marker} hidden />
  const { id } = preview
  return (
    <>
      <span ref={marker} hidden />
      <SurfaceBoundary
        key={id}
        place="overlay"
        onClose={() =>
          dispatch(workspaceActions.linkPreviewStepped({ kind: "closed", id }))
        }
      >
        <Suspense fallback={null}>
          <linkPreviewSurface.Surface
            preview={preview}
            landing={landing}
            container={home}
          />
        </Suspense>
      </SurfaceBoundary>
    </>
  )
}
