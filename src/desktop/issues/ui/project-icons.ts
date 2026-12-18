import { hueOf, projectFace, type FaceKind } from "../../ui/app-face/app-face"
import { useProjectIcon } from "../../ui/app-face/project-icons"

export function useProjectFace(
  id: string,
  name: string,
): { readonly face: FaceKind; readonly hue: number | null } {
  const icon = useProjectIcon(id)
  return {
    face: projectFace(id, name),
    hue: icon?.src ? icon.hue : hueOf(name),
  }
}
