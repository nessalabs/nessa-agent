import { hueOf } from "../../ui/app-face/app-face"
import { useProjectIcon } from "../../ui/app-face/project-icons"

export function useProjectFace(
  id: string,
  name: string,
): { readonly hue: number | null } {
  const icon = useProjectIcon(id)
  return { hue: icon?.src ? icon.hue : hueOf(name) }
}
