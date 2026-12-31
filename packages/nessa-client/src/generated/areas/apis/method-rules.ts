/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
  "apiRequests.list": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: [
      "session_not_found",
      "session_works_elsewhere",
      "api_requests_not_answered",
      "api_requests_busy",
    ],
  },
  "apiRequests.get": {
    changes: false,
    repeat: "safe",
    requestId: false,
    errors: [
      "session_not_found",
      "session_works_elsewhere",
      "api_request_gone",
      "api_request_too_large",
      "api_requests_not_answered",
      "api_requests_busy",
    ],
  },
}
