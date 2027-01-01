import { useRef } from "react"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import type { Heading } from "../model/words"

const worthAMenu = 5

export function Contents({
  headings,
  onChoose,
}: {
  headings: readonly Heading[]
  onChoose: (heading: Heading, at: number) => void
}) {
  const chosen = useRef<number>(undefined)
  if (headings.length < worthAMenu) return null
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <button type="button" className="defs-pick">
          Contents
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        className="defs-long-menu"
        onCloseAutoFocus={(event: Event) => {
          const at = chosen.current
          chosen.current = undefined
          if (at === undefined) return
          event.preventDefault()
          onChoose(headings[at], at)
        }}
      >
        {headings.map((heading, at) => (
          <MenuItem
            key={heading.line}
            className={heading.isDeep ? "defs-deep" : "defs-top"}
            onSelect={() => {
              chosen.current = at
            }}
          >
            {heading.text}
          </MenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
