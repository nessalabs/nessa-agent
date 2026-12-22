import type { ReactNode } from "react"
import { ChevronDown } from "lucide-react"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../ui/menu"
import "./publish.css"

export function Pick<T extends string>({
  value,
  names,
  label,
  disabled = false,
  onPick,
  extra,
}: {
  value: T
  names: Readonly<Record<T, string>>
  label: string
  disabled?: boolean
  onPick: (value: T) => void
  extra?: ReactNode
}) {
  const choices = Object.keys(names) as T[]
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="publish-pick"
          disabled={disabled}
          aria-label={`${label}: ${names[value]}`}
        >
          <span>{names[value]}</span>
          <ChevronDown aria-hidden="true" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <MenuRadioGroup
          value={value}
          onValueChange={(next) => {
            const found = choices.find((choice) => choice === next)
            if (found && found !== value) onPick(found)
          }}
        >
          {choices.map((choice) => (
            <MenuRadioItem key={choice} value={choice}>
              {names[choice]}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        {extra}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
