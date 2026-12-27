export const sandboxMethods = {
  proxyReady: "ui/notifications/sandbox-proxy-ready",
  resourceReady: "ui/notifications/sandbox-resource-ready",
  cspViolation: "ui/notifications/sandbox-csp-violation",
  appLeft: "ui/notifications/sandbox-app-left",
  appCheck: "ui/notifications/sandbox-app-check",
} as const

export const frameTokenSlot = "__nessa_frame_token__"

export const sandboxPrefix = "ui/notifications/sandbox-"
