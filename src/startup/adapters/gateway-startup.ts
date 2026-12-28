import { gatewayStartup, onGatewayStartup, retryGatewayStartup } from "../../host"
import type { GatewayStartupSource } from "../application/ports"

export const nativeGatewayStartup: GatewayStartupSource = {
  snapshot: gatewayStartup,
  subscribe: onGatewayStartup,
  retry: retryGatewayStartup,
}
