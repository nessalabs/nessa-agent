import { hueOf } from "../app-face/app-face"
import { useProjectIcon, type ProjectIcon } from "../app-face/project-icons"
import { GlassFolder } from "./glass-folder"

export function folderHue(icon: ProjectIcon | undefined, name: string): number | null {
  return icon?.src ? icon.hue : hueOf(name)
}

export function ProjectFolder({ id, name }: { id: string; name: string }) {
  return <GlassFolder hue={folderHue(useProjectIcon(id), name)} />
}
