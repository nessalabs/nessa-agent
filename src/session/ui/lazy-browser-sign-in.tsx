import { lazy, Suspense, type ComponentProps } from "react"
import type { BrowserSignIn } from "./browser-sign-in"

const BrowserSignInView = lazy(() =>
  import("./browser-sign-in").then((module) => ({ default: module.BrowserSignIn })),
)

export function LazyBrowserSignIn(props: ComponentProps<typeof BrowserSignIn>) {
  return (
    <Suspense fallback={null}>
      <BrowserSignInView {...props} />
    </Suspense>
  )
}
