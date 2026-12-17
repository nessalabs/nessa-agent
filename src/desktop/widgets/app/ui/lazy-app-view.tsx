import { Suspense, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { WidgetWaiting } from "../../ui/widget-line"
import type { AppView } from "./app-view"

type AppViewProps = ComponentProps<typeof AppView>

export const appView = lazySurface<AppViewProps>("App", () =>
  import("./app-view").then((module) => ({ default: module.AppView })),
)

export function LazyAppView(props: AppViewProps) {
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={<WidgetWaiting name={props.plugin.name} />}>
        <appView.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}
