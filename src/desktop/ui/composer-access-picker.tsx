import {
  ComposerAccessModeIcon,
  composerAccessModeLabels,
  type ComposerAccessModeValue,
} from "@nessa-ui/react/composer-access-mode"
import { said, type ComposerAccess } from "./composer"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
  MenuShortcut,
} from "./menu"
import { tooltip } from "./tooltip"

const accessModes = [
  "ask-approval",
  "auto-approval",
  "full-access",
] as const satisfies readonly ComposerAccessModeValue[]

export function AccessModeRows({ access }: { access: ComposerAccess | undefined }) {
  return (
    <MenuRadioGroup
      value={access?.value ?? "ask-approval"}
      onValueChange={(next) => {
        const mode = accessModes.find((each) => each === next)
        if (mode && mode !== access?.value) access?.onChange(mode)
      }}
    >
      {accessModes.map((mode) => (
        <MenuRadioItem
          key={mode}
          value={mode}
          data-access={mode}
          disabled={!access || access.unavailable?.[mode] !== undefined}
        >
          <ComposerAccessModeIcon value={mode} />
          {composerAccessModeLabels[mode]}
          {access?.unavailable?.[mode] ? (
            <MenuShortcut>{access.unavailable[mode]}</MenuShortcut>
          ) : null}
        </MenuRadioItem>
      ))}
    </MenuRadioGroup>
  )
}

export function ComposerAccessPicker({
  access,
  side,
}: {
  access: ComposerAccess | undefined
  side: "top" | "bottom"
}) {
  const mode = access?.value ?? "ask-approval"
  const label = composerAccessModeLabels[mode]
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="desktop-chip desktop-composer-access"
          data-access-mode={mode}
          aria-label={`Access: ${label}`}
          disabled={!access}
          {...said(access?.note)}
          {...tooltip(access?.note?.text ?? "Access", { side: "above" })}
        >
          <ComposerAccessModeIcon value={mode} />
          <span>{label}</span>
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent side={side} align="end" sideOffset={6}>
        <AccessModeRows access={access} />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
