import {
  refusalAmong,
  SecretRefusalCode,
  type ClientGroups,
  type Secrets,
} from "@nessa/client/internal"
import type { Answered, SecretsGateway } from "../model/named-secrets"
import type { SecretRefusal } from "../model/secret-step"

const refusalOf = refusalAmong(SecretRefusalCode)

function whyOf(cause: unknown): SecretRefusal {
  const code = refusalOf(cause)
  switch (code) {
    case undefined:
      return "unanswered"
    case "not_signed_in":
      return "not_allowed"
    case "busy":
    case "invalid_request":
      return "unavailable"
    default:
      return code
  }
}

export function secretsGateway(
  connected: () => Promise<Pick<ClientGroups, "account">>,
): SecretsGateway {
  const ask = async (
    call: (account: ClientGroups["account"]) => Promise<Secrets>,
  ): Promise<Answered<Secrets>> => {
    try {
      return { ok: true, value: await call((await connected()).account) }
    } catch (cause) {
      return { ok: false, why: whyOf(cause) }
    }
  }
  return {
    list: (sessionId) =>
      ask((account) => account.listSecrets(sessionId ? { sessionId } : {})),
    keep: ({ name, value, service }, keptIn, sessionId) =>
      ask((account) =>
        account.setSecret({
          name,
          value,
          sessionId,
          keptIn,
          ...(service ? { service } : {}),
        }),
      ),
    lend: (name, sessionId) => ask((account) => account.lendSecret({ name, sessionId })),
    replace: (name, value, sessionId) =>
      ask((account) => account.replaceSecret({ name, value, sessionId })),
    revoke: (name, sessionId) =>
      ask((account) => account.revokeSecret({ name, sessionId })),
    forget: (name) => ask((account) => account.deleteSecret({ name })),
  }
}
