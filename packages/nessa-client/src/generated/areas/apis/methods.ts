/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  ApiRequestsGetParams,
  ApiRequestsGetResult,
  ApiRequestsListParams,
  ApiRequestsListResult,
} from "./types.js"

export interface AreaMethods {
  "apiRequests.list": {
    params: ApiRequestsListParams
    result: ApiRequestsListResult
    errors:
      | "session_not_found"
      | "session_works_elsewhere"
      | "api_requests_not_answered"
      | "api_requests_busy"
  }
  "apiRequests.get": {
    params: ApiRequestsGetParams
    result: ApiRequestsGetResult
    errors:
      | "session_not_found"
      | "session_works_elsewhere"
      | "api_request_gone"
      | "api_request_too_large"
      | "api_requests_not_answered"
      | "api_requests_busy"
  }
}

export const areaMethodNames = {
  ApiRequestsList: "apiRequests.list",
  ApiRequestsGet: "apiRequests.get",
} as const
export const areaReadyMethods = ["apiRequests.list", "apiRequests.get"] as const
export const areaMethodGrants = {
  "apiRequests.list": "terminals.manage",
  "apiRequests.get": "terminals.manage",
} as const
export const areaEventNames = {} as const
