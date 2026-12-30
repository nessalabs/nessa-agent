import type { Answered, SavedSecret, SavedSecrets } from "../model/named-secrets"
import type { SecretsGateway } from "../model/named-secrets"

const missing = { ok: false, why: "secret_not_found" } as const

export function sampleSecretsGateway(first: readonly SavedSecret[] = []): SecretsGateway {
  const saved = new Map(first.map((secret) => [secret.name, secret]))
  const values = new Map<string, string>()
  const taken = new Set<string>()
  const given = new Set<string>()
  const at = (name: string, sessionId: string) => `${name} ${sessionId}`
  const told = (sessionId?: string): Answered<SavedSecrets> => ({
    ok: true,
    value: {
      items: [...saved.values()].map(({ inSession, ...secret }) => {
        if (sessionId === undefined) return secret
        const here = at(secret.name, sessionId)
        return {
          ...secret,
          inSession: given.has(here) || (inSession === true && !taken.has(here)),
        }
      }),
      vaultLocked: false,
    },
  })
  const give = (name: string, sessionId: string) => {
    given.add(at(name, sessionId))
    taken.delete(at(name, sessionId))
    return told(sessionId)
  }
  return {
    list: async (sessionId) => told(sessionId),
    keep: async ({ name, value, service }, keptIn, sessionId) => {
      if (saved.has(name) && values.get(name) !== value)
        return { ok: false, why: "secret_name_taken" }
      values.set(name, value)
      saved.set(name, {
        name,
        lastFour: value.slice(-4),
        keptIn,
        ...(service ? { service } : {}),
      })
      return give(name, sessionId)
    },
    lend: async (name, sessionId) => (saved.has(name) ? give(name, sessionId) : missing),
    replace: async (name, value, sessionId) => {
      const secret = saved.get(name)
      if (!secret) return missing
      values.set(name, value)
      saved.set(name, { ...secret, lastFour: value.slice(-4) })
      return told(sessionId)
    },
    revoke: async (name, sessionId) => {
      if (!saved.has(name)) return missing
      given.delete(at(name, sessionId))
      taken.add(at(name, sessionId))
      return told(sessionId)
    },
    forget: async (name) => {
      saved.delete(name)
      values.delete(name)
      return told()
    },
  }
}
