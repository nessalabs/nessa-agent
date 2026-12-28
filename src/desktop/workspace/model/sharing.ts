import type { LinkedDevice } from "../../model/linked-device"

export type ShareRole = "read" | "comment" | "drive"

export type ToolPreset = "read_only_tools" | "no_shell" | "ask_everything" | "all"

export type ToolPolicy =
  | {
      readonly kind: "preset"
      readonly preset: ToolPreset
    }
  | {
      readonly kind: "rules"
      readonly allow: readonly string[]
      readonly deny: readonly string[]
    }

export interface ShareGrant {
  readonly credentialId: string
  readonly role: ShareRole
  readonly policy?: ToolPolicy
  readonly policyRevision: number
  readonly grantedAtMs: number
}

export type ShareTarget = LinkedDevice

export interface SharingLimits {
  readonly patterns: number
}

export interface SharingChoices {
  readonly targets: readonly ShareTarget[]
  readonly limits: SharingLimits
}

export interface ShareRequest {
  readonly credentialId: string
  readonly role: ShareRole
  readonly policy?: ToolPolicy
  readonly expectedPolicyRevision: number
}

export type SharingFailure =
  | "not-paired"
  | "invalid"
  | "deleted"
  | "not-found"
  | "busy"
  | "storage"
  | "audit"
  | "not-configured"
  | "refused"
  | "signed-out"
  | "unenforceable"
  | "changed"
  | "other"
  | "unanswered"

export function patternCount(policy: ToolPolicy): number {
  return policy.kind === "rules" ? policy.allow.length + policy.deny.length : 0
}

export function patternsFrom(text: string, kept: readonly string[] = []): string[] {
  const pieces = text.split(/[\n,]/)
  const joined = kept.filter((pattern) => pattern.includes(","))
  const longest = Math.max(1, ...joined.map((pattern) => pattern.split(",").length))
  const patterns: string[] = []
  for (let at = 0; at < pieces.length;) {
    let taken = 1
    for (let span = Math.min(longest, pieces.length - at); span > 1; span--) {
      const whole = pieces
        .slice(at, at + span)
        .join(",")
        .trim()
      if (joined.includes(whole)) {
        taken = span
        break
      }
    }
    const pattern = pieces
      .slice(at, at + taken)
      .join(",")
      .trim()
    if (pattern.length > 0) patterns.push(pattern)
    at += taken
  }
  return patterns
}

export interface ShareDraft {
  readonly credentialId: string | null
  readonly basis: number | null
  readonly role: ShareRole
  readonly preset: ToolPreset | "custom"
  readonly allow: string
  readonly deny: string
  readonly kept: readonly string[]
}

export function emptyDraft(credentialId: string | null): ShareDraft {
  return {
    credentialId,
    basis: null,
    role: "read",
    preset: "read_only_tools",
    allow: "",
    deny: "",
    kept: [],
  }
}

function draftPatterns(draft: ShareDraft): { allow: string[]; deny: string[] } {
  return {
    allow: patternsFrom(draft.allow, draft.kept),
    deny: patternsFrom(draft.deny, draft.kept),
  }
}

export type DraftHold = "no-target" | "changed" | "no-pattern" | "too-many-patterns"

export function requestFrom(
  draft: ShareDraft,
  grants: readonly ShareGrant[],
  limits: SharingLimits,
):
  | { readonly ok: true; readonly request: ShareRequest }
  | { readonly ok: false; readonly reason: DraftHold } {
  if (draft.credentialId === null) return { ok: false, reason: "no-target" }
  const held = grants.find((grant) => grant.credentialId === draft.credentialId)
  if ((held?.policyRevision ?? null) !== draft.basis)
    return { ok: false, reason: "changed" }
  const expected = { expectedPolicyRevision: draft.basis ?? 0 }
  if (draft.role !== "drive")
    return {
      ok: true,
      request: { credentialId: draft.credentialId, role: draft.role, ...expected },
    }
  const policy: ToolPolicy =
    draft.preset === "custom"
      ? { kind: "rules", ...draftPatterns(draft) }
      : { kind: "preset", preset: draft.preset }
  if (policy.kind === "rules") {
    if (patternCount(policy) === 0) return { ok: false, reason: "no-pattern" }
    if (Math.max(policy.allow.length, policy.deny.length) > limits.patterns)
      return { ok: false, reason: "too-many-patterns" }
  }
  return {
    ok: true,
    request: { credentialId: draft.credentialId, role: "drive", policy, ...expected },
  }
}

export function draftFromGrant(grant: ShareGrant): ShareDraft {
  const base: ShareDraft = {
    ...emptyDraft(grant.credentialId),
    basis: grant.policyRevision,
    role: grant.role,
  }
  const policy = grant.policy
  if (!policy) return base
  return policy.kind === "preset"
    ? { ...base, preset: policy.preset }
    : {
        ...base,
        preset: "custom",
        allow: policy.allow.join(", "),
        deny: policy.deny.join(", "),
        kept: [...policy.allow, ...policy.deny],
      }
}

export function draftSettled(
  draft: ShareDraft,
  changed: string,
  held: number | null,
): ShareDraft {
  return draft.credentialId === changed ? { ...draft, basis: held } : draft
}

export function draftRestarted(
  draft: ShareDraft,
  grants: readonly ShareGrant[],
): ShareDraft {
  const device = draft.credentialId
  if (device === null) return draft
  const grant = grants.find((each) => each.credentialId === device)
  return grant ? draftFromGrant(grant) : emptyDraft(device)
}
