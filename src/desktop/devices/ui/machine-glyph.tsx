import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"

export function MachineGlyph({
  icon,
  quiet,
}: {
  icon: DesktopIconRole
  quiet?: boolean
}) {
  return (
    <span className="settings-row-glyph" data-quiet={quiet ? "" : undefined}>
      <DesktopIcon name={icon} size={20} />
    </span>
  )
}
