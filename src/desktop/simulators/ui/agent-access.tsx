import type { DesktopIconRole } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../ui/menu"

export type AgentMay = "everything" | "reading" | "nothing"

const choices: readonly {
  readonly may: AgentMay
  readonly icon: DesktopIconRole
  readonly label: string
  readonly name: string
  readonly note: string
}[] = [
  {
    may: "everything",
    icon: "agentUses",
    label: "Agent can use it",
    name: "Can use it",
    note: "Taps, types and looks",
  },
  {
    may: "reading",
    icon: "agentLooks",
    label: "Agent can look",
    name: "Can look",
    note: "Sees the screen, touches nothing",
  },
  {
    may: "nothing",
    icon: "agentKeptOut",
    label: "Agent can’t use it",
    name: "Can’t use it",
    note: "Only you see and touch it",
  },
]

export function AgentAccess({
  may,
  onChange,
}: {
  may: AgentMay
  onChange: (may: AgentMay) => void
}) {
  const current = choices.find((choice) => choice.may === may)
  if (!current) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton
          icon={current.icon}
          label={current.label}
          className="artifact-action"
          data-agent-may={may}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="agent-access-menu">
        <MenuLabel>This chat’s agent</MenuLabel>
        <MenuRadioGroup
          value={may}
          onValueChange={(next) => {
            const chosen = choices.find((choice) => choice.may === next)
            if (chosen && chosen.may !== may) onChange(chosen.may)
          }}
        >
          {choices.map((choice) => (
            <MenuRadioItem key={choice.may} value={choice.may}>
              <span className="agent-access-choice">
                <span>{choice.name}</span>
                <span className="agent-access-note">{choice.note}</span>
              </span>
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
