import { Fragment } from "react"
import {
  MenuItem,
  MenuLabel,
  MenuSeparator,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
} from "../ui/menu"
import { hostPath } from "./browser-address"
import { useBookmarks } from "./bookmarks"
import { bookmarkFolders } from "./model/bookmarks"
import { SiteIcon } from "./site-icon"

export function BookmarksSubmenu({
  onOpen,
  onShowAll,
}: {
  onOpen: (url: string) => void
  onShowAll?: () => void
}) {
  const folders = bookmarkFolders(useBookmarks().items).filter(
    (folder) => folder.bookmarks.length > 0,
  )
  return (
    <MenuSub>
      <MenuSubTrigger>Bookmarks</MenuSubTrigger>
      <MenuSubContent
        sideOffset={4}
        className="workspace-browser-bookmarks desktop-slim-scroll"
      >
        {onShowAll ? (
          <>
            <MenuItem onSelect={onShowAll}>Show all bookmarks</MenuItem>
            <MenuSeparator />
          </>
        ) : null}
        {folders.length === 0 ? <MenuItem disabled>No bookmarks yet</MenuItem> : null}
        {folders.map((folder, at) => (
          <Fragment key={folder.id ?? ""}>
            {at > 0 ? <MenuSeparator /> : null}
            <MenuLabel>{folder.path}</MenuLabel>
            {folder.bookmarks.map((each) => (
              <MenuItem
                key={each.id}
                title={hostPath(each.url)}
                onSelect={() => onOpen(each.url)}
              >
                <SiteIcon url={each.url} />
                <span className="workspace-browser-bookmark-name">{each.name}</span>
              </MenuItem>
            ))}
          </Fragment>
        ))}
      </MenuSubContent>
    </MenuSub>
  )
}
