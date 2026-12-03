import {
  ownerKey,
  peopleCount,
  sameOwner,
  type OwnerChoice,
  type TeamOwner,
} from "../model/owner"
import { RadioList } from "./radio-list"
import { OwnerMark } from "./team-marks"
import "./teams.css"

export function OwnerChoices({
  label,
  choices,
  picked,
  onPick,
  disabled,
}: {
  label: string
  choices: readonly OwnerChoice[]
  picked: TeamOwner | undefined
  onPick: (owner: TeamOwner) => void
  disabled?: boolean
}) {
  return (
    <RadioList
      label={label}
      disabled={disabled}
      items={choices.map((choice) => ({
        key: ownerKey(choice.owner),
        checked: picked !== undefined && sameOwner(picked, choice.owner),
        disabled: choice.outside === true,
        onPick: () => onPick(choice.owner),
        content: (
          <>
            <OwnerMark owner={choice.owner} name={choice.name} />
            <span className="teams-row-text">
              <span className="teams-row-name">{choice.name}</span>
              {choice.outside ? (
                <span className="teams-row-detail">You’re not in {choice.name}</span>
              ) : choice.current ? (
                <span className="teams-row-detail">Owns it now</span>
              ) : null}
            </span>
            {choice.people !== undefined ? (
              <span className="teams-row-side">{peopleCount(choice.people)}</span>
            ) : null}
          </>
        ),
      }))}
    />
  )
}
