import { toolPolicyBounds } from "@nessa/client/internal"
import { SharingError, type SharingSource } from "../../application/ports"
import type { ShareGrant, ShareTarget, SharingFailure } from "../../model/sharing"

export const sampleShareTargets: readonly ShareTarget[] = [
  { credentialId: "sample-phone", issuedAt: 1_760_000_000, access: "shared" },
  { credentialId: "sample-tablet", issuedAt: 1_759_000_000, access: "shared" },
]

type Method = "grants" | "choices" | "share" | "unshare"

export interface InMemorySharing extends SharingSource {
  readonly calls: readonly {
    readonly method: Method
    readonly sessionId?: string
    readonly credentialId?: string
    readonly expectedPolicyRevision?: number
    readonly requestId?: string
  }[]
}

export function inMemorySharing(options: {
  readonly targets?: readonly ShareTarget[]
  readonly now: () => number
  readonly refuse?: (method: Method) => SharingFailure | undefined
}): InMemorySharing {
  const targets = options.targets ?? sampleShareTargets
  const now = options.now
  let grants: Readonly<Record<string, readonly ShareGrant[]>> = {}
  let revision = 0
  const calls: InMemorySharing["calls"][number][] = []
  const held = (sessionId: string) =>
    Object.hasOwn(grants, sessionId) ? grants[sessionId] : []
  const refused = (method: Method) => {
    const reason = options.refuse?.(method)
    if (reason) throw new SharingError(reason)
  }
  const expecting = (sessionId: string, credentialId: string, expected: number) => {
    const grant = held(sessionId).find((each) => each.credentialId === credentialId)
    if ((grant?.policyRevision ?? 0) !== expected) throw new SharingError("changed")
    return grant
  }
  return {
    calls,
    async grants(sessionId) {
      calls.push({ method: "grants", sessionId })
      refused("grants")
      return held(sessionId)
    },
    async choices() {
      calls.push({ method: "choices" })
      refused("choices")
      return { targets, limits: toolPolicyBounds }
    },
    async share(sessionId, request, requestId) {
      calls.push({
        method: "share",
        sessionId,
        credentialId: request.credentialId,
        expectedPolicyRevision: request.expectedPolicyRevision,
        requestId,
      })
      refused("share")
      if (!targets.some((target) => target.credentialId === request.credentialId))
        throw new SharingError("not-paired")
      const existing = expecting(
        sessionId,
        request.credentialId,
        request.expectedPolicyRevision,
      )
      if (
        existing &&
        existing.role === request.role &&
        JSON.stringify(existing.policy) === JSON.stringify(request.policy)
      )
        return existing.policyRevision
      revision += 1
      const grant: ShareGrant = {
        credentialId: request.credentialId,
        role: request.role,
        ...(request.policy ? { policy: request.policy } : {}),
        policyRevision: revision,
        grantedAtMs: existing?.grantedAtMs ?? now(),
      }
      const before = held(sessionId)
      grants = {
        ...grants,
        [sessionId]: existing
          ? before.map((each) => (each === existing ? grant : each))
          : [...before, grant],
      }
      return revision
    },
    async unshare(sessionId, credentialId, expectedPolicyRevision, requestId) {
      calls.push({
        method: "unshare",
        sessionId,
        credentialId,
        expectedPolicyRevision,
        requestId,
      })
      refused("unshare")
      expecting(sessionId, credentialId, expectedPolicyRevision)
      grants = {
        ...grants,
        [sessionId]: held(sessionId).filter(
          (grant) => grant.credentialId !== credentialId,
        ),
      }
    },
  }
}
