import { macUserAgent } from "../model/keyboard"

export const isMac = macUserAgent(
  typeof navigator === "undefined" ? "" : navigator.userAgent,
)
