import { Suspense, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { WidgetWaiting } from "../../ui/widget-line"
import { serverPortsCode } from "../adapters/gateway/server-ports-code"
import type { AppView } from "./app-view"

type AppViewProps = ComponentProps<typeof AppView>

export const appView = lazySurface<AppViewProps>("App", async () => {
  const [module] = await Promise.all([import("./app-view"), serverPortsCode.request()])
  return { default: module.AppView }
})

export function LazyAppView(props: AppViewProps) {
  return (
    <SurfaceBoundary place="inline">
      <Suspense
        fallback={
          <WidgetWaiting name={props.plugin.name} className="widget-app-waiting" />
        }
      >
        <appView.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}
