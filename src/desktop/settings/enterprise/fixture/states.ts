export const previewStates = [
  "ofOne",
  "served",
  "admin",
  "confirming",
  "join",
  "start",
  "stale",
  "ofOneStale",
  "old",
  "partial",
  "reading",
  "notConfigured",
  "noView",
  "failed",
] as const

export type PreviewState = (typeof previewStates)[number]
