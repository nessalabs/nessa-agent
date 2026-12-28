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
export {
  OrgLinkProvider,
  useMacLinkStatus,
  useOrgLink,
  type MacLinkStatusState,
  type OrgLink,
} from "./ui/org-link-context"
export {
  macClient,
  organizationClient,
  type SignedInClient,
} from "./adapters/link-clients"
