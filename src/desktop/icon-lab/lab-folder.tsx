import { useProjectFace } from "../issues/ui/project-icons"
import { FolderArt, greyFolders } from "./icon-lab"
import { hueOf } from "../ui/app-face/app-face"
import { useProjectIcon } from "../ui/app-face/project-icons"
import { StyledFolder, type FolderStyle } from "./folder-styles"

const asked = new URLSearchParams(globalThis.location?.search).get("folder")
const styles: readonly string[] = ["pages", "tab", "glass", "cover", "outline"]
const style = asked && styles.includes(asked) ? (asked as FolderStyle) : null

export function LabFolder({ id, name }: { id: string; name: string; size: number }) {
  const { hue } = useProjectFace(id, name)
  const src = useProjectIcon(id)?.src ?? null
  const own = hue ?? hueOf(name)
  if (style)
    return (
      <span className="lab-folder">
        <StyledFolder style={style} hue={own} src={src} />
      </span>
    )
  return <FolderArt hue={greyFolders ? null : hue} paper={own} />
}
