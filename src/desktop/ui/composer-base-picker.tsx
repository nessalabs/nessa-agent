import { placeNames } from "../workspace/model/chat-base"
import { DesktopIcon } from "./icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
} from "./menu"
import { tooltip } from "./tooltip"

export interface ComposerBase {
  readonly from: string | undefined
  readonly start: string | undefined
  readonly current: string | undefined
  readonly branches: readonly string[] | undefined
  readonly whole: boolean
  readonly open: boolean
  readonly onChange: (from: string | undefined) => void
  readonly onAsk: () => void
}

const projectFolder = "folder"
const ownWorktree = "own"

export function ComposerBasePicker({
  base,
  side,
}: {
  base: ComposerBase
  side: "top" | "bottom"
}) {
  const { from, start, current, branches, whole, open, onChange, onAsk } = base
  const own = from !== undefined
  const place = placeNames[own ? "own" : "folder"]
  const branch = own ? `from ${from}` : current && `on ${current}`
  const startsFrom = from ?? start
  return (
    <DropdownMenu onOpenChange={(next) => next && onAsk()}>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="desktop-chip desktop-composer-base"
          data-own-worktree={own ? "" : undefined}
          aria-label={`Works in: ${[place, branch].filter(Boolean).join(", ")}`}
          disabled={!open}
          {...tooltip(
            open ? "Where this chat works" : "Fixed once the first message is sent",
            { side: "above" },
          )}
        >
          <DesktopIcon name={own ? "branch" : "folder"} />
          <span>{place}</span>
          {branch ? <span className="desktop-composer-base-branch">{branch}</span> : null}
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side={side}
        align="start"
        sideOffset={6}
        className="desktop-composer-base-menu"
      >
        <MenuRadioGroup
          value={own ? ownWorktree : projectFolder}
          onValueChange={(next) =>
            onChange(next === ownWorktree ? startsFrom : undefined)
          }
        >
          <MenuRadioItem value={projectFolder} className="desktop-composer-base-place">
            <DesktopIcon name="folder" />
            <PlaceWords name={placeNames.folder} detail="Changes your files directly" />
          </MenuRadioItem>
          <MenuRadioItem
            value={ownWorktree}
            disabled={startsFrom === undefined}
            className="desktop-composer-base-place"
          >
            <DesktopIcon name="branch" />
            <PlaceWords name={placeNames.own} detail="Keeps your files as they are" />
          </MenuRadioItem>
        </MenuRadioGroup>
        {own ? (
          <>
            <MenuSeparator />
            <MenuSub>
              <MenuSubTrigger disabled={!branches}>
                <span className="desktop-composer-base-from">{`From ${from}`}</span>
              </MenuSubTrigger>
              <MenuSubContent
                collisionPadding={8}
                className="desktop-composer-base-branches"
              >
                <MenuRadioGroup value={from} onValueChange={onChange}>
                  {(branches ?? []).map((each) => (
                    <MenuRadioItem key={each} value={each}>
                      <span className="desktop-composer-base-from">{each}</span>
                    </MenuRadioItem>
                  ))}
                </MenuRadioGroup>
                {whole ? null : <MenuLabel>Not all branches are shown</MenuLabel>}
              </MenuSubContent>
            </MenuSub>
          </>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function PlaceWords({ name, detail }: { name: string; detail: string }) {
  return (
    <span className="desktop-composer-base-words">
      <span>{name}</span>
      <small>{detail}</small>
    </span>
  )
}
