export {
  linkedOrganization,
  linkMac,
  type MacClient,
  type OrganizationClient,
  type OrgLinkPorts,
  type SignedInOrganization,
} from "./adapters/org-link-gateway"
export { offerKeeper, type OfferKeeper } from "./application/offer-keeper"
export { MacOrganization } from "./ui/mac-organization"
export { OrgLinkProvider, useOrgLink, type OrgLink } from "./ui/org-link-context"
