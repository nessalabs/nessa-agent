/**
 * Devices: the hub's machine, its clouds and the phones linked to it, as the
 * side rail's Devices page shows them. `ui/add-gateway.tsx` creates PeerRead
 * invitations; `adapters/gateway-pairing.ts` owns the separate explicit Human
 * session. `ui/gateway-invitation.ts` keeps selected page facts together;
 * `model/gateway-pairing.ts` formats the quoted enrollment command.
 * Phones introduced through Nessa Cloud (ADR 2111): `model/introduced-phones.ts`
 * says them, `adapters/introduced-phones.ts` reads them off the wire,
 * `adapters/devices-gateway.ts` follows `pairing.waiting`, and
 * `ui/allow-phone-dialog.tsx` is the one Allow dialog, which Settings ›
 * Linked devices opens too; `adapters/phone-notices.ts` announces each new one,
 * in the browser and in the window (`ui/phone-request-notices.tsx`), and
 * `ui/waiting-phones.ts` counts them for the sidebar's badge.
 * Composed in `main.tsx` (its gateway) and `desktop-window.tsx` (its page).
 */
export {
  devicesGateway,
  type DevicesClient,
  type DevicesGateway,
} from "./adapters/devices-gateway"
export { browserPhoneNotifier, waitingPhoneNotices } from "./adapters/phone-notices"
export { DevicesProvider } from "./ui/devices-context"
export { PhoneRequestNotices } from "./ui/phone-request-notices"
export { useWaitingPhoneCount } from "./ui/waiting-phones"
export const loadDevicesView = () => import("./ui/devices-view")
