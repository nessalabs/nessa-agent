import type { ProductCredentialMetadata } from "../../generated/product.js"

const utf8 = new TextEncoder()

export function credential(item: ProductCredentialMetadata): void {
  if (item.expiresAtSeconds !== null && item.expiresAtSeconds <= item.issuedAtSeconds)
    throw new Error("credential response has invalid lifetime")
  if (item.grants.some((grant) => grant.resource.organizationId !== item.organizationId))
    throw new Error("credential response has invalid grant")
}

export function credentialPrecedes(first: string, second: string): boolean {
  const left = utf8.encode(first)
  const right = utf8.encode(second)
  for (const [index, byte] of left.entries()) {
    const other = right[index]
    if (other === undefined) return false
    if (byte !== other) return byte < other
  }
  return left.length < right.length
}

export function credentialPage(
  page: { credentials: ProductCredentialMetadata[]; outdated?: string[]; next?: string },
  after: string | undefined,
): void {
  let previous = after
  for (const item of page.credentials) {
    credential(item)
    if (previous !== undefined && !credentialPrecedes(previous, item.id))
      throw new Error("credential list returned an invalid continuation order")
    previous = item.id
  }
  const listed = new Set(page.credentials.map(({ id }) => id))
  if (page.outdated?.some((id) => !listed.has(id)))
    throw new Error("credential list names an outdated credential it does not list")
  if (page.next !== undefined && page.next !== page.credentials.at(-1)?.id)
    throw new Error("credential list returned an invalid continuation")
}
