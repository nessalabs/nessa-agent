/**
 * What the Devices page says about the Mac and the organizations the window
 * is signed in to. The Mac's own `organization.getLink` is the only source of
 * whether and where it is linked; each organization's `organization.listKeys` names it.
 */

export interface OrganizationFacts {
  readonly gatewayId: string
  readonly organizationId: string
  readonly name: string
  readonly keys: readonly string[]
  readonly relay?: string
}

export interface MacLinkStatus {
  /** The Mac's own key; absent while the Mac's native linking is off. */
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
      /** The organization the window is signed in to, when it is. */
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

/** An organization key as the confirm dialog shows it: its first 16 hex digits in fours. */
export function fingerprint(key: string): string {
  return (key.slice(0, 16).match(/.{1,4}/g) ?? []).join(" ")
}
