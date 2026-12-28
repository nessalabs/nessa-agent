const text: Readonly<Record<string, string>> = {
  forbidden: "Only an enterprise admin can change this.",
  not_allowed: "Only an enterprise admin can change this.",
  enterprise_last_admin: "The enterprise needs an admin.",
  enterprise_view_too_old: "Can’t reach the enterprise right now.",
  unavailable: "Can’t reach the enterprise right now.",
  enterprise_sign_in_required: "Sign in again to change the enterprise.",
  sign_in_failed: "Couldn’t sign you in. Try again.",
  sign_in_unavailable: "This gateway has no sign-in to confirm it’s you.",
  revision_moved: "Something changed. Try again.",
  invite_unknown: "That invite is gone.",
  invite_spent: "That invite was already used.",
  invite_expired: "That invite has expired.",
  invite_token_invalid: "That isn’t a valid invite.",
  identity_source_mismatch: "Some people sign in another way.",
  org_already_in_enterprise: "This organization is already in an enterprise.",
  enterprise_refused: "The enterprise can’t take this organization yet.",
  person_unknown: "That person is gone.",
  person_removed: "That person was removed from the enterprise.",
}

export const adminRefusalText = (code: string): string =>
  (Object.hasOwn(text, code) ? text[code] : undefined) ??
  "Couldn’t change the enterprise."
