/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
  "services.list": { changes: false, repeat: "safe", requestId: false },
  "services.start": { changes: true, repeat: "once", requestId: true },
  "services.stop": { changes: true, repeat: "once", requestId: true },
  "services.remove": { changes: true, repeat: "safe", requestId: true },
  "services.getLog": { changes: false, repeat: "safe", requestId: false },
  "services.listFound": { changes: false, repeat: "safe", requestId: false },
}
