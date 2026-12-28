import {
  AwayKeyRefusalCode,
  refusalAmong,
  type AwayKeys,
  type ClientGroups,
} from "@nessa/client/internal"
import type { AwayKeysTold } from "../model/away-keys"

export interface AwayKeysGateway {
  read(): Promise<AwayKeysTold>
  save(agent: string, key: string): Promise<AwayKeysTold>
  remove(agent: string): Promise<AwayKeysTold>
}

const refusalOf = refusalAmong(AwayKeyRefusalCode)

export function awayKeysGateway(
  connected: () => Promise<Pick<ClientGroups, "agents">>,
): AwayKeysGateway {
  const ask = async (
    call: (agents: ClientGroups["agents"]) => Promise<AwayKeys>,
  ): Promise<AwayKeysTold> => {
    try {
      return { ok: true, keys: (await call((await connected()).agents)).items }
    } catch (cause) {
      return { ok: false, refusal: refusalOf(cause) ?? "unanswered" }
    }
  }
  return {
    read: () => ask((agents) => agents.listAwayKeys()),
    save: (agent, key) => ask((agents) => agents.setAwayKey({ agent, key })),
    remove: (agent) => ask((agents) => agents.deleteAwayKey({ agent })),
  }
}
