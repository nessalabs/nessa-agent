import type { ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuShortcut,
} from "../../ui/menu"
import { gatewayStatusLabel } from "../../workspace/model/gateway-id"
import { ALL_COMPUTERS, type Computer, type ComputerFilter } from "../model/computers"
import { computerIcon } from "./computers"

export function ComputerSwitch({
  computers,
  filter,
  onChoose,
}: {
  computers: readonly Computer[]
  filter: ComputerFilter
  onChoose: (filter: ComputerFilter) => void
}): ReactNode {
  const picked =
    filter === "all"
      ? undefined
      : computers.find((computer) => computer.gatewayId === filter.gatewayId)
  const value = picked?.gatewayId ?? ALL_COMPUTERS
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button type="button" className="issues-computer-switch" data-filter={value}>
          <DesktopIcon
            name={picked ? computerIcon(picked) : "workspace"}
            className="issues-place-glyph"
          />
          <span>{picked?.label ?? "All computers"}</span>
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        sideOffset={4}
        className="issues-computer-menu"
        aria-label="Show computers"
      >
        <MenuRadioGroup
          value={value}
          onValueChange={(next) =>
            onChoose(next === ALL_COMPUTERS ? "all" : { gatewayId: next })
          }
        >
          <MenuRadioItem value={ALL_COMPUTERS}>
            <DesktopIcon name="workspace" />
            All computers
          </MenuRadioItem>
          <MenuSeparator />
          {computers.map((computer) => (
            <MenuRadioItem
              key={computer.gatewayId}
              value={computer.gatewayId}
              disabled={computer.kind !== "local" && computer.status !== "connected"}
              data-computer={computer.gatewayId}
            >
              <DesktopIcon name={computerIcon(computer)} />
              {computer.label}
              {computer.kind !== "local" && computer.status !== "connected" ? (
                <MenuShortcut>{gatewayStatusLabel(computer.status)}</MenuShortcut>
              ) : null}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
