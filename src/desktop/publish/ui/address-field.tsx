import { Check } from "lucide-react"
import { nameFault, tidyAddressName, type AddressOffer } from "../model/page"
import "./publish.css"

export function addressFault(
  name: string,
  { longest }: AddressOffer,
  taken: boolean,
): string | undefined {
  const fault = nameFault(name, longest)
  if (fault === "empty") return "Needs a name"
  if (fault === "too_long") return `At most ${longest} letters`
  if (fault === "characters") return "Can’t end with a dash"
  return taken ? "Taken" : undefined
}

export function AddressField({
  name,
  address,
  taken,
  disabled,
  onName,
}: {
  name: string
  address: AddressOffer
  taken: boolean
  disabled: boolean
  onName: (name: string) => void
}) {
  const fault = addressFault(name, address, taken)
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
      <small data-bad={fault === undefined ? undefined : ""} role="status">
        {fault ?? <Check aria-label="Can be used" />}
      </small>
    </label>
  )
}
