import { DesktopIcon, DesktopIconProvider, iconFamilyDrawings } from "../../ui/icons"

export function ChoiceCheck() {
  return (
    <span className="settings-choice-check">
      <DesktopIconProvider icons={iconFamilyDrawings.nessa}>
        <DesktopIcon name="check" />
      </DesktopIconProvider>
    </span>
  )
}
