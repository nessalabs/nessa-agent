/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
  "services.list": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: ["session_not_found"],
  },
  "services.start": {
    changes: true,
    repeat: "once",
    requestId: true,
    errors: [
      "session_not_found",
      "service_not_found",
      "service_port_taken",
      "service_is_stopping",
      "service_runs_already",
      "services_too_many",
      "service_cannot_run_here",
    ],
  },
  "services.stop": {
    changes: true,
    repeat: "once",
    requestId: true,
    errors: ["session_not_found", "service_not_found", "service_still_runs"],
  },
  "services.remove": {
    changes: true,
    repeat: "safe",
    requestId: true,
    errors: ["session_not_found", "service_not_found", "service_still_runs"],
  },
  "services.getLog": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: ["session_not_found", "service_not_found"],
  },
}
