import type { HostKind } from "../../host/features"

export type WorkspaceBackend = "host" | "browser" | "sample" | "seeded"

export function workspaceBackend(
  host: HostKind,
  search: string,
  sample = false,
): WorkspaceBackend {
  const params = new URLSearchParams(search)
  if (host === "browser" && params.has("gateway")) return "browser"
  if (host === "browser" && params.has("seeded")) return "seeded"
  if (sample || host === "browser") return "sample"
  return "host"
}
