/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  "ApiRequest" | "ApiRequestsGetResult" | "ApiRequestsListResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  ApiRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":16,"maxLength":16,"pattern":"^[0-9a-f]{16}$"},"file":{"type":["string"],"minLength":1,"maxLength":1024},"name":{"type":["string"],"minLength":1,"maxLength":400},"method":{"type":["string"],"minLength":1,"maxLength":32},"address":{"type":["string"],"maxLength":400},"mark":{"type":["string"],"minLength":16,"maxLength":16,"pattern":"^[0-9a-f]{16}$"}},"required":["id","file","method","address","mark"]}',
  ApiRequestsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"method":{"type":["string"],"minLength":1,"maxLength":32},"address":{"type":["string"],"maxLength":40960},"headers":{"type":["string"],"maxLength":40960},"body":{"type":["string"],"maxLength":40960},"bodyFile":{"type":["string"],"minLength":1,"maxLength":1024},"mark":{"type":["string"],"minLength":16,"maxLength":16,"pattern":"^[0-9a-f]{16}$"}},"required":["method","address","headers","body","mark"]}',
  ApiRequestsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":500,"items":{"$ref":"ApiRequest"}},"hasMore":{"type":["boolean"]}},"required":["items","hasMore"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "apiRequests.list": ["ApiRequestsListResult"],
  "apiRequests.get": ["ApiRequestsGetResult"],
}
export const areaMethodChanges = {} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "apiRequests.list": [
    "session_not_found",
    "session_works_elsewhere",
    "api_requests_not_answered",
    "api_requests_busy",
  ],
  "apiRequests.get": [
    "session_not_found",
    "session_works_elsewhere",
    "api_request_gone",
    "api_request_too_large",
    "api_requests_not_answered",
    "api_requests_busy",
  ],
}
