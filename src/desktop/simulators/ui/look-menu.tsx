import { useState } from "react"
import { IconButton } from "../../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "../../ui/menu"
import type { SimulatorsSource } from "../application/ports"
import { shownSize, textSizes, type Look } from "../model/look"
import type { Trouble } from "../model/phone-session"
import { troubleOf } from "../model/words"

const appearances = [
  { appearance: "light", name: "Light" },
  { appearance: "dark", name: "Dark" },
] as const

export function LookMenu({
  source,
  phoneId,
  onTrouble,
}: {
  source: SimulatorsSource
  phoneId: string
  onTrouble: (trouble: Trouble) => void
}) {
  const [look, setLook] = useState<Look>()
  const read = async () => {
    setLook(undefined)
    const answer = await source.look(phoneId)
    if (answer.ok) setLook(answer.value)
    else onTrouble(troubleOf("look", answer))
  }
  const change = async (next: Look) => {
    const answer = await source.setLook(phoneId, next)
    if (!answer.ok) onTrouble(troubleOf("look", answer))
  }
  return (
    <DropdownMenu onOpenChange={(isOpen) => void (isOpen && read())}>
      <DropdownMenuTrigger asChild>
        <IconButton
          icon="appearance"
          label="Light, dark and text size"
          size="lg"
          tooltipSide="below"
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="center" sideOffset={10}>
        <MenuRadioGroup value={look?.appearance ?? ""}>
          {appearances.map(({ appearance, name }) => (
            <MenuRadioItem
              key={appearance}
              value={appearance}
              onSelect={() => void change({ appearance })}
            >
              {name}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        <MenuSeparator />
        <MenuLabel>Text size</MenuLabel>
        <MenuRadioGroup value={shownSize(look?.textSize) ?? ""}>
          {textSizes.map(({ size, name }) => (
            <MenuRadioItem
              key={size}
              value={size}
              onSelect={() => void change({ textSize: size })}
            >
              {name}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
