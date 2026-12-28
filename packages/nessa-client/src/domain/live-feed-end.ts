import type { LiveFeedEnd as GatewayEnd } from "../generated/product.js"

export type LiveFeedEnd = GatewayEnd | "busy" | "lost" | "failed"
