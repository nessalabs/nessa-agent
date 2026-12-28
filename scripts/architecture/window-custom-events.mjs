import { withoutComments } from "./without-comments.mjs"

export const WINDOW_CUSTOM_EVENT_ALLOWLIST = new Set(["src/desktop/adapters/titlebar.ts"])

export const WINDOW_CUSTOM_EVENT_PATTERN = /\bnew CustomEvent(?:<[^>]*>)?\(/

export function windowCustomEventViolations(path, text) {
  if (!path.startsWith("src/") || /\.(?:test|spec)\.tsx?$/.test(path)) return []
  if (WINDOW_CUSTOM_EVENT_ALLOWLIST.has(path)) return []
  if (!WINDOW_CUSTOM_EVENT_PATTERN.test(withoutComments(text))) return []
  return [
    "uses window CustomEvent for in-app pub/sub; use the typed desktopEventBus (src/desktop/adapters/desktop-event-bus.ts) or a closure-local listener Set instead",
  ]
}
