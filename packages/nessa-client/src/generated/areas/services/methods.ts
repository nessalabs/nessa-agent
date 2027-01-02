/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  ServicesGetLogParams,
  ServicesGetLogResult,
  ServicesListFoundParams,
  ServicesListFoundResult,
  ServicesListParams,
  ServicesListResult,
  ServicesRemoveParams,
  ServicesStartParams,
  ServicesStartResult,
  ServicesStopParams,
  ServicesStopResult,
} from "./types.js"
import type { EmptyResult } from "../shared/types.js"

export interface AreaMethods {
  "services.list": {
    params: ServicesListParams
    result: ServicesListResult
    errors: "session_not_found"
  }
  "services.start": {
    params: Omit<ServicesStartParams, "requestId">
    result: ServicesStartResult
    requestId: true
    errors:
      | "session_not_found"
      | "service_not_found"
      | "service_port_taken"
      | "service_is_stopping"
      | "service_runs_already"
      | "services_too_many"
      | "service_cannot_run_here"
  }
  "services.stop": {
    params: Omit<ServicesStopParams, "requestId">
    result: ServicesStopResult
    requestId: true
    errors: "session_not_found" | "service_not_found" | "service_still_runs"
  }
  "services.remove": {
    params: Omit<ServicesRemoveParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "session_not_found" | "service_not_found" | "service_still_runs"
  }
  "services.getLog": {
    params: ServicesGetLogParams
    result: ServicesGetLogResult
    errors: "session_not_found" | "service_not_found"
  }
  "services.listFound": {
    params: ServicesListFoundParams
    result: ServicesListFoundResult
    errors: "session_not_found" | "session_works_elsewhere" | "services_not_looked_for"
  }
}

export const areaMethodNames = {
  ServicesList: "services.list",
  ServicesStart: "services.start",
  ServicesStop: "services.stop",
  ServicesRemove: "services.remove",
  ServicesGetLog: "services.getLog",
  ServicesListFound: "services.listFound",
} as const
export const areaReadyMethods = [
  "services.list",
  "services.start",
  "services.stop",
  "services.remove",
  "services.getLog",
  "services.listFound",
] as const
export const areaMethodGrants = {
  "services.list": "terminals.manage",
  "services.start": "terminals.manage",
  "services.stop": "terminals.manage",
  "services.remove": "terminals.manage",
  "services.getLog": "terminals.manage",
  "services.listFound": "terminals.manage",
} as const
export const areaEventNames = {} as const
