import { openSettings } from "../../../settings"
import { isMac } from "../../../adapters/platform"
import { commandLabel } from "../../../model/keyboard"
import { IdentityButton, IdentityRow } from "../../../ui/identity"
import { SidebarViewToggle, useSidebarView } from "./sidebar-view"

/**
 * The sidebar's left-aligned foot: nessa's mark, which flips the sidebar
 * between Tasks and Places where the window has both, then "nessa Studio",
 * which opens Settings.
 */
export function IdentityFooter() {
  const view = useSidebarView()
  return (
    <IdentityRow
      className="workspace-identity"
      mark={view ? <SidebarViewToggle view={view} /> : "studio"}
    >
      <IdentityButton
        product="Studio"
        label="nessa Studio Settings"
        shortcut={`${commandLabel(isMac)},`}
        onClick={() => openSettings()}
      />
    </IdentityRow>
  )
}
