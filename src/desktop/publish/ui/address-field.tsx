import { tidyAddressName, type AddressOffer, type NameFault } from "../model/page"
import "./publish.css"

export type AddressFault = NameFault | "taken" | "not_allowed"

function faultWords(fault: AddressFault, { longest }: AddressOffer): string {
  switch (fault) {
    case "empty":
      return "Needs a name"
    case "too_long":
      return `At most ${longest} letters`
    case "characters":
      return "Can’t end with a dash"
    case "taken":
      return "Taken"
    case "not_allowed":
      return "Can’t be used"
  }
}

export function AddressField({
  name,
  address,
  fault,
  disabled,
  onName,
}: {
  name: string
  address: AddressOffer
  fault: AddressFault | undefined
  disabled: boolean
  onName: (name: string) => void
}) {
  return (
    <label className="publish-field publish-address">
      <input
        aria-label="Address"
        aria-invalid={fault !== undefined}
        value={name}
        disabled={disabled}
        spellCheck={false}
        autoCapitalize="none"
        autoComplete="off"
        size={Math.max(4, name.length)}
        onChange={(event) =>
          onName(tidyAddressName(event.target.value).replace(/^-/, ""))
        }
      />
      <span>{address.ending}</span>
      <small role="status">{fault ? faultWords(fault, address) : null}</small>
    </label>
  )
}
