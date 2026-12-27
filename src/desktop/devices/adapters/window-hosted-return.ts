import { hasNativeHost } from "../../../host"
import type { HostedReturnPort } from "./hosted-return"

export const windowHostedReturn: HostedReturnPort = async () => {
  const { browserHostedReturn, nativeHostedReturn } = await import("./hosted-return")
  return (
    hasNativeHost() ? nativeHostedReturn() : browserHostedReturn(window.location.origin)
  )()
}
