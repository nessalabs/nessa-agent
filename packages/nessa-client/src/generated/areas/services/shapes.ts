/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "FoundServer"
  | "Service"
  | "ServiceState"
  | "ServicesGetLogResult"
  | "ServicesListFoundResult"
  | "ServicesListResult"
  | "ServicesStartResult"
  | "ServicesStopResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  FoundServer:
    '{"type":["object"],"additionalProperties":false,"properties":{"port":{"type":["integer"],"minimum":1,"maximum":65535},"program":{"type":["string"],"minLength":1,"maxLength":128},"folder":{"type":["string"],"minLength":1,"maxLength":400},"onLocalhost":{"type":["boolean"]}},"required":["port","program","onLocalhost"]}',
  Service:
    '{"type":["object"],"additionalProperties":false,"properties":{"serviceId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"name":{"type":["string"],"minLength":1,"maxLength":40},"command":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"port":{"type":["integer"],"minimum":1,"maximum":65535},"run":{"type":["integer"],"minimum":1,"maximum":4294967295},"state":{"$ref":"ServiceState"},"leftOver":{"type":["boolean"]},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["serviceId","name","command","run","state","leftOver","startedAtMs"]}',
  ServiceState:
    '{"type":["string"],"enum":["starting","running","answering","stopping","still_running","stopped","ended","failed"]}',
  ServicesGetLogResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"run":{"type":["integer"],"minimum":1,"maximum":4294967295},"text":{"type":["string"],"maxLength":28672,"x-utf8MaxBytes":28672},"cut":{"type":["boolean"]}},"required":["run","text","cut"]}',
  ServicesListFoundResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"FoundServer"}},"hasMore":{"type":["boolean"]}},"required":["items","hasMore"]}',
  ServicesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":32,"items":{"$ref":"Service"}}},"required":["items"]}',
  ServicesStartResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"service":{"$ref":"Service"}},"required":["service"]}',
  ServicesStopResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"service":{"$ref":"Service"}},"required":["service"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "services.list": ["ServicesListResult"],
  "services.start": ["ServicesStartResult"],
  "services.stop": ["ServicesStopResult"],
  "services.remove": ["EmptyResult"],
  "services.getLog": ["ServicesGetLogResult"],
  "services.listFound": ["ServicesListFoundResult"],
}
export const areaMethodChanges = {} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "services.list": ["session_not_found"],
  "services.start": [
    "session_not_found",
    "service_not_found",
    "service_port_taken",
    "service_is_stopping",
    "service_runs_already",
    "services_too_many",
    "service_cannot_run_here",
  ],
  "services.stop": ["session_not_found", "service_not_found", "service_still_runs"],
  "services.remove": ["session_not_found", "service_not_found", "service_still_runs"],
  "services.getLog": ["session_not_found", "service_not_found"],
  "services.listFound": [
    "session_not_found",
    "session_works_elsewhere",
    "services_not_looked_for",
  ],
}
