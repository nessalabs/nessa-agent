/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** Why no request was read from a project's files. session_not_found: the caller has no such session. session_works_elsewhere: it has no folder on this computer. api_request_gone: no file has it any more. api_request_too_large: it does not fit one answer. api_requests_not_answered: the reader ended without an answer. api_requests_busy: too many are read at once. */
export const ApiRequestErrorCode = {
  SessionNotFound: "session_not_found",
  SessionWorksElsewhere: "session_works_elsewhere",
  ApiRequestGone: "api_request_gone",
  ApiRequestTooLarge: "api_request_too_large",
  ApiRequestsNotAnswered: "api_requests_not_answered",
  ApiRequestsBusy: "api_requests_busy",
} as const
export type ApiRequestErrorCode =
  (typeof ApiRequestErrorCode)[keyof typeof ApiRequestErrorCode]
/** One HTTP request that a .http or .rest file of a project has written down. */
export interface ApiRequest {
  /** Names the request while its file, its name and the number of requests of that name stay the same. Without a name, its method and address as written. */
  id: string
  /** The file, from the session's folder. */
  file: string
  /** The name the file gives it, cut to 200 letters. Left out when it has none. */
  name?: string
  /** Its HTTP method as written. */
  method: string
  /** Its address with the file's own values filled in, cut to 200 letters. */
  address: string
  /** Changes when the text of the request does. */
  mark: string
}
/** Look for the requests in the .http and .rest files of a session's folder (apiRequests.list). The folder and four below it are looked through, by a program that is stopped when it is late. */
export interface ApiRequestsListParams {
  /** The session whose folder has the requests. */
  sessionId: string
}
/** The requests that were found, in the order of their files (apiRequests.list). */
export interface ApiRequestsListResult {
  /** The requests. */
  items: ApiRequest[]
  /** There are more, or not every folder was looked through. */
  hasMore: boolean
}
/** Read one request whole (apiRequests.get). */
export interface ApiRequestsGetParams {
  /** The session whose folder has the requests. */
  sessionId: string
  /** Names the request while its file, its name and the number of requests of that name stay the same. Without a name, its method and address as written. */
  id: string
}
/** One request as its file has it, with the file's own values filled in (apiRequests.get). What gets its value only when it is sent stays as {{name}}. Together at most 40 KiB. */
export interface ApiRequestsGetResult {
  /** Its HTTP method as written. */
  method: string
  /** Its address. */
  address: string
  /** Its headers, one in a line, without comments. */
  headers: string
  /** Its body. */
  body: string
  /** The file that has its body, as written. Its bytes are not read. */
  bodyFile?: string
  /** Changes when the text of the request does. */
  mark: string
}
