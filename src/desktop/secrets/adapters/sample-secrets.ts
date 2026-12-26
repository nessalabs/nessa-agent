import type { Answered, SavedSecret, SavedSecrets } from "../model/named-secrets"
import type { SecretsGateway } from "../model/named-secrets"

export function sampleSecretsGateway(first: readonly SavedSecret[] = []): SecretsGateway {
  const saved = new Map(first.map((secret) => [secret.name, secret]))
  const values = new Map<string, string>()
  const told = (): Answered<SavedSecrets> => ({
    ok: true,
    value: { items: [...saved.values()], vaultLocked: false },
  })
  return {
    list: async () => told(),
    keep: async ({ name, value, service }, keptIn) => {
      if (saved.has(name) && values.get(name) !== value)
        return { ok: false, why: "secret_name_taken" }
      values.set(name, value)
      saved.set(name, {
        name,
        lastFour: value.slice(-4),
        keptIn,
        ...(service ? { service } : {}),
      })
      return told()
    },
    lend: async (name) =>
      saved.has(name) ? told() : { ok: false, why: "secret_not_found" },
    forget: async (name) => {
      saved.delete(name)
      values.delete(name)
      return told()
    },
  }
}
