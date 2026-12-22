import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { MenuItem, MenuSeparator } from "../../ui/menu"
import type { AnyoneRole, PersonRole } from "../model/page"
import type { PagePerson } from "../model/people"
import { Pick } from "./pick"
import "./publish.css"

export const roleNames: Readonly<Record<AnyoneRole, string>> = {
  edit: "Can edit",
  comment: "Can comment",
  view: "Can view",
}

export function personPlace({ state, here, checkCode }: PagePerson): string {
  if (state === "invited") return "Invited"
  if (state === "waiting_for_key")
    return checkCode ? `Waiting for access · Number ${checkCode}` : "Waiting for access"
  return here ? "Here now" : "Away"
}

export function PersonAvatar({
  person,
}: {
  person: { readonly personId: string; readonly name: string }
}) {
  return (
    <RandomAvatar className="publish-avatar" seed={person.personId} name={person.name} />
  )
}

export function PersonRow({
  person,
  place = personPlace(person),
  disabled = false,
  onRole,
  onRemove,
}: {
  person: PagePerson
  place?: string
  disabled?: boolean
  onRole?: (role: PersonRole) => void
  onRemove?: () => void
}) {
  const { name, role } = person
  return (
    <li className="publish-row">
      <PersonAvatar person={person} />
      <span className="publish-row-text">
        <span className="publish-row-name">{name}</span>
        <small>{place}</small>
      </span>
      {role === "owner" ? (
        <span className="publish-quiet">Owner</span>
      ) : role === "build" ? (
        onRemove ? (
          <button
            type="button"
            className="publish-text"
            disabled={disabled}
            aria-label={`Remove ${name}`}
            onClick={onRemove}
          >
            Remove
          </button>
        ) : (
          <span className="publish-quiet">Builder</span>
        )
      ) : onRole ? (
        <Pick<AnyoneRole>
          value={role}
          names={roleNames}
          label={`What ${name} can do`}
          disabled={disabled}
          onPick={onRole}
          extra={
            onRemove ? (
              <>
                <MenuSeparator />
                <MenuItem onSelect={onRemove}>Remove</MenuItem>
              </>
            ) : null
          }
        />
      ) : (
        <span className="publish-quiet">{roleNames[role]}</span>
      )}
    </li>
  )
}
