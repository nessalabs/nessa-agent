export type ShareRefusal =
  | "not_allowed"
  | "invalid"
  | "share-gone"
  | "subject-gone"
  | "changed"
  | "full"
  | "unavailable"

export class ShareRefused extends Error {
  readonly refusal: ShareRefusal

  constructor(refusal: ShareRefusal, cause: unknown) {
    super(`The share was not changed: ${refusal}`, { cause })
    this.refusal = refusal
    this.name = "ShareRefused"
  }
}

const retry = "That didn't go through. Try again."

const texts: Readonly<Record<ShareRefusal, string>> = {
  not_allowed: "Only someone in the owning team can share it.",
  invalid: "That can't be shared like that. Pick an end date after today.",
  "share-gone": "That isn't there any more.",
  "subject-gone": "That person or team isn't in this organization any more.",
  changed: "Someone changed this share just now. Here it is as it stands.",
  full: "This is shared with as many people as it can be.",
  unavailable: retry,
}

export const shareRefusalText = (error: unknown): string =>
  error instanceof ShareRefused ? texts[error.refusal] : retry

export const shareChanged = (error: unknown): boolean =>
  error instanceof ShareRefused && error.refusal === "changed"
