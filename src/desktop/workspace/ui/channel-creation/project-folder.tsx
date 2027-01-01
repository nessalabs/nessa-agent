import { ChoiceMenu, type ChoiceOption } from "../../../ui/choice-menu"
import { DesktopIcon } from "../../../ui/icons"
import { pathName } from "../../model/channel-draft"

type Place = "new" | "chosen" | "choose"

const face = (text: string) => (
  <span className="new-project-face">
    <DesktopIcon name="folder" size={14} />
    <span>{text}</span>
  </span>
)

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
  const options: ChoiceOption<Place>[] = [
    { id: "new", label: "a new folder", face: face("Works in a new folder") },
    ...(folder === null
      ? []
      : [
          {
            id: "chosen" as const,
            label: pathName(folder),
            face: face(`Works in ${pathName(folder)}`),
          },
        ]),
    { id: "choose", label: "Choose a folder…", face: face("Choose a folder…") },
  ]
  return (
    <ChoiceMenu
      tone="quiet"
      label="Agents work in"
      className="new-project-option new-project-where"
      value={folder === null ? "new" : "chosen"}
      options={options}
      disabled={disabled}
      onChange={(next) => (next === "choose" ? onChoose() : onNew())}
    />
  )
}
