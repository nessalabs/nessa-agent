export interface OrganizationFacts {
  readonly gatewayId: string
  readonly organizationId: string
  readonly name: string
  readonly keys: readonly string[]
  readonly relay?: string
}

export interface MacLinkStatus {
  readonly gatewayKey?: string
  readonly link?: {
    readonly organizationId: string
    readonly organizationName: string
    readonly registeredUntilMs: number
  }
}

export type MacLinkView =
  | { readonly kind: "reading" }
  | {
      readonly kind: "linked"
      readonly name: string
      readonly organization?: OrganizationFacts
    }
  | { readonly kind: "unlinked"; readonly organizations: readonly OrganizationFacts[] }
  | { readonly kind: "off"; readonly organizations: readonly OrganizationFacts[] }

export function macLinkView(
  status: MacLinkStatus | undefined,
  organizations: readonly OrganizationFacts[],
): MacLinkView {
  if (status === undefined) return { kind: "reading" }
  const link = status.link
  if (link)
    return {
      kind: "linked",
      name: link.organizationName,
      organization: organizations.find(
        (each) => each.organizationId === link.organizationId,
      ),
    }
  if (status.gatewayKey === undefined) return { kind: "off", organizations }
  return { kind: "unlinked", organizations }
}

export function fingerprint(key: string): string {
  return (key.slice(0, 16).match(/.{1,4}/g) ?? []).join(" ")
}
