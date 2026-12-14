export {
  linkedGateway,
  linkedOrganization,
  linkMac,
  supportsOrgGuestReach,
  type MacClient,
  type OrganizationClient,
  type OrgLinkPorts,
  type SignedInOrganization,
} from "./application/link-mac"
export { offerKeeper, type OfferKeeper } from "./application/offer-keeper"
export { MacOrganization } from "./ui/mac-organization"
export { OrgLinkProvider, useOrgLink, type OrgLink } from "./ui/org-link-context"
