import { inTauri } from "./window"
import { browser } from "./browser"
import type { HostFeatures } from "./features"
import { linux } from "./linux"
import { macos } from "./macos"
import { other } from "./other"

export function resolveHost(
  ua = typeof navigator === "undefined" ? "" : navigator.userAgent,
  tauri = inTauri,
): HostFeatures {
  if (!tauri) return browser
  if (ua.includes("Mac")) return macos
  if (ua.includes("Linux")) return linux
  return other
}

export const host: HostFeatures = resolveHost()
