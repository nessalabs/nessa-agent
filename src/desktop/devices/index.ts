/**
 * Devices: the hub's machine, its clouds and the phones linked to it, as the
 * side rail's Devices page shows them. `ui/add-gateway.tsx` creates PeerRead
 * invitations; `adapters/gateway-pairing.ts` owns the separate explicit Human
 * session. `ui/gateway-invitation.ts` keeps selected page facts together;
 * `model/gateway-pairing.ts` formats the quoted enrollment command.
 * Composed in `main.tsx` (its gateway) and `desktop-window.tsx` (its page).
 */
export {
  devicesGateway,
  type DevicesClient,
  type DevicesGateway,
} from "./adapters/devices-gateway"
export { browserPhoneNotifier, waitingPhoneNotices } from "./adapters/phone-notices"
export type { HostedReturnPort } from "./adapters/hosted-return"
export type { AddOrganizationProps } from "./ui/add-organization"
export { DevicesProvider } from "./ui/devices-context"
export { PhoneRequestNotices } from "./ui/phone-request-notices"
export { useWaitingPhoneCount } from "./ui/waiting-phones"
export const loadAddOrganization = () => import("./ui/add-organization")
export const loadHostedReturn = () => import("./adapters/hosted-return")
export const loadDevicesView = () => import("./ui/devices-view")
