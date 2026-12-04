import { Suspense, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import type { ShareDialog } from "./share-dialog"
import type { SharedWithSection } from "./shared-with-section"

const shareDialogSurface = lazySurface<ComponentProps<typeof ShareDialog>>(
  "Share",
  () => import("./share-dialog"),
)
const sharedWithYouSurface = lazySurface<object>(
  "Shared with you",
  () => import("./shared-with-you"),
)

const sharedWithSurface = lazySurface<ComponentProps<typeof SharedWithSection>>(
  "Shared with",
  () => import("./shared-with-section"),
)

/** A project Access page's Shared with section, loaded when the page first shows. */
export function LazySharedWithSection(props: ComponentProps<typeof SharedWithSection>) {
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <sharedWithSurface.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}

/** The Share… dialog, loaded when it first opens. */
export function LazyShareDialog(props: ComponentProps<typeof ShareDialog>) {
  return (
    <SurfaceBoundary place="overlay" onClose={() => props.onDone(false)}>
      <Suspense fallback={null}>
        <shareDialogSurface.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}

/** Shared with you's page, loaded when it first shows. */
export function LazySharedWithYouPage() {
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <sharedWithYouSurface.Surface />
      </Suspense>
    </SurfaceBoundary>
  )
}
