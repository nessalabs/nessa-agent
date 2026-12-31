/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
/** The codes any method may be refused with. */
export const sharedRefusals = [
  "invalid_request",
  "not_allowed",
  "not_signed_in",
  "too_large",
  "busy",
  "unavailable",
  "not_supported",
  "revision_moved",
  "request_reused",
] as const
export type SharedRefusal = (typeof sharedRefusals)[number]
export const areaEventNames = {
  ConnectionChallenged: "connection.challenged",
  ConnectionEnded: "connection.ended",
} as const
