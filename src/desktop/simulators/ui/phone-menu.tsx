import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuShortcut,
} from "../../ui/menu"
import { isTablet, type Phone } from "../model/phones"

export function PhoneMenu({
  phone,
  phones,
  isOn,
  onPick,
  onTurnOff,
}: {
  phone: Phone
  phones: readonly Phone[]
  isOn: boolean
  onPick: (phoneId: string) => void
  onTurnOff: () => void
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button type="button" className="phone-menu-button">
          <DesktopIcon name={isTablet(phone) ? "tablet" : "phone"} />
          <span className="phone-menu-name">{phone.name}</span>
          <span className="phone-menu-system">{phone.system}</span>
          <DesktopIcon name="chevronDown" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="phone-menu">
        <MenuLabel>On this Mac</MenuLabel>
        <MenuRadioGroup value={phone.phoneId} onValueChange={onPick}>
          {phones.map(({ phoneId, name, system, power }) => (
            <MenuRadioItem key={phoneId} value={phoneId}>
              {name}
              <MenuShortcut>{power === "on" ? "On" : system}</MenuShortcut>
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        {isOn ? (
          <>
            <MenuSeparator />
            <MenuItem inset onSelect={onTurnOff}>
              Turn off
            </MenuItem>
          </>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
