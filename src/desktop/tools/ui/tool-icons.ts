import type { ProjectTool } from "@nessa/client/internal"
import type { DesktopIconRole } from "../../ui/icons"

export const toolIcons: Readonly<Record<ProjectTool, DesktopIconRole>> = {
  services: "server",
  keys: "key",
  database: "database",
  api: "api",
}
