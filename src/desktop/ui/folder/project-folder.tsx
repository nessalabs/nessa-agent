import { hueOf } from "../app-face/app-face"
import { useProjectIcon } from "../app-face/project-icons"
import { GlassFolder } from "./glass-folder"

export function ProjectFolder({ id, name }: { id: string; name: string }) {
  const icon = useProjectIcon(id)
  return <GlassFolder hue={icon?.src ? icon.hue : hueOf(name)} />
}
