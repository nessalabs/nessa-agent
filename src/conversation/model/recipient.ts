export type KnownPerson = {
  readonly names: readonly string[]
  readonly complete: boolean
  readonly picture?: string
}

export type Recipient = {
  readonly name: string
  readonly address?: string
  readonly note?: string
  readonly picture?: string
}

export function readableAddress(address: string): string {
  const number = /^\+1(\d{3})(\d{3})(\d{4})$/.exec(address)
  return number ? `+1 (${number[1]}) ${number[2]}-${number[3]}` : address
}

export function recipientOf(
  { to, address }: { readonly to: string; readonly address?: string },
  known: KnownPerson | undefined,
): Recipient {
  if (address === undefined) return { name: to }
  const shown = { name: to, address: readableAddress(address) }
  if (!known) return shown
  const [name, ...others] = known.names
  if (name === undefined) return { ...shown, note: "Not in your Contacts" }
  if (known.names.length === 1 && name === address.trim())
    return { ...shown, note: "No name in your Contacts", picture: known.picture }
  if (others.length > 0)
    return {
      ...shown,
      note: known.names.join(" or ") + (known.complete ? "" : " or others"),
    }
  return { ...shown, name, picture: known.picture }
}
