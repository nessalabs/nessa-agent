import { useWorkspaceDispatch } from "../../workspace/adapters/store/hooks"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { chooseInNewTab } from "../adapters/store/project-tabs-commands"
import { Tile } from "./new-tab"

export function LibraryNewTab({ space, tab }: { space: string; tab: string }) {
  const dispatch = useWorkspaceDispatch()
  return (
    <section className="library-new-tab" data-tab={tab} aria-label="Open">
      <Tile
        autoFocus
        icon={<DesktopIcon name="library" />}
        label="Artifacts"
        onOpen={() => dispatch(chooseInNewTab(space, tab, { kind: "artifacts" }))}
      />
      <Tile
        icon={<DesktopIcon name="site" />}
        label="Web browser"
        onOpen={() => dispatch(chooseInNewTab(space, tab, { kind: "browser", url: "" }))}
      />
    </section>
  )
}
