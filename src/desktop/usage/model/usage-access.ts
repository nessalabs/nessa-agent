export type UsageAccess = "unknown" | "open" | "closed"

export type UsageAccessRead =
  | { readonly kind: "none" }
  | { readonly kind: "reading" }
  | { readonly kind: "answered" }
  | { readonly kind: "failed"; readonly forbidden: boolean }

export function usageAccess(read: UsageAccessRead): UsageAccess {
  switch (read.kind) {
    case "none":
    case "answered":
      return "open"
    case "reading":
      return "unknown"
    case "failed":
      return read.forbidden ? "closed" : "open"
  }
}
