import { Suspense, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import type { ShareBox } from "./share-box"

const shareBox = lazySurface<ComponentProps<typeof ShareBox>>("Share", () =>
  import("./share-box").then((module) => ({ default: module.ShareBox })),
)

export function ShareBoxSurface(props: ComponentProps<typeof ShareBox>) {
  return (
    <SurfaceBoundary place="overlay" onClose={props.onClose}>
      <Suspense fallback={null}>
        <shareBox.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}
