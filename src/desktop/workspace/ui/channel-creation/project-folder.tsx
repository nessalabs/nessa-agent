import { ChoiceMenu, type ChoiceOption } from "../../../ui/choice-menu"
import { DesktopIcon } from "../../../ui/icons"
import { pathName } from "../../model/channel-draft"

type Place = "new" | "chosen" | "choose"

const option = (id: Place, label: string, title?: string): ChoiceOption<Place> => ({
  id,
  label,
  face: (
    <span className="new-project-face" title={title}>
      <DesktopIcon name="folder" size={14} />
      <span>{label}</span>
    </span>
  ),
})

export function ProjectFolder({
  folder,
  disabled,
  onChoose,
  onNew,
}: {
  folder: string | null
  disabled: boolean
  onChoose: () => void
  onNew: () => void
}) {
  return (
    <ChoiceMenu
      tone="quiet"
      label="Folder"
      className="new-project-option new-project-where"
      value={folder === null ? "new" : "chosen"}
      options={[
        option("new", "Works in a new folder"),
        ...(folder === null
          ? []
          : [option("chosen", `Works in ${pathName(folder)}`, folder)]),
        option("choose", "Choose a folder…"),
      ]}
      disabled={disabled}
      onChange={(next) => (next === "choose" ? onChoose() : onNew())}
    />
  )
}
