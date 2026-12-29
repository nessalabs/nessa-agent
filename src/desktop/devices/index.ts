export {
  devicesGateway,
  type DevicesGateway,
  type PairingNews,
} from "./adapters/devices-gateway"
export { browserPhoneNotifier, waitingPhoneNotices } from "./adapters/phone-notices"
export type { HostedReturnPort } from "./adapters/hosted-return"
export { windowHostedReturn } from "./adapters/window-hosted-return"
export type { AddOrganizationProps } from "./ui/add-organization"
export { awsTile } from "./model/aws-standing"
export { DevicesGatewayContext, DevicesProvider } from "./ui/devices-context"
export { PhoneRequestNotices } from "./ui/phone-request-notices"
export { useWaitingPhoneCount } from "./ui/waiting-phones"
export const loadAddOrganization = () => import("./ui/add-organization")
export const loadAwsSetup = () => import("./ui/aws-setup")
export const loadDevicesView = () => import("./ui/devices-view")
export const loadMachinesView = () => import("./ui/machines-view")
