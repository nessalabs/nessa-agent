import {
  Agent37ErrorCode,
  refusalCode,
  type Agent37Status,
  type ClientGroups,
  type Cloud,
  type CloudChoice,
} from "@nessa/client/internal"
/** Narrow settings dependency. The key is passed directly to the
 * authenticated client and is never retained in the workspace store or
 * browser storage. */
export interface Agent37Gateway {
  read(): Promise<Agent37Status>
  save(key: string): Promise<Agent37Status>
  disconnect(): Promise<Agent37Status>
  cloud(): Promise<CloudChoice>
  chooseCloud(cloud: Cloud): Promise<CloudChoice>
}
export function agent37Failure(cause: unknown): string {
  return refusalCode(cause) === Agent37ErrorCode.Agent37Unavailable
    ? "Agent37 refused this key, or its runtime template is not published in this workspace."
    : "Agent37 could not be connected. Check your key and connection, then try again."
}

export function agent37Gateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
): Agent37Gateway {
  return {
    read: async () => (await connected()).machines.getAgent37Status(),
    save: async (key) => (await connected()).machines.connectAgent37({ key }),
    disconnect: async () => (await connected()).machines.disconnectAgent37(),
    cloud: async () => (await connected()).machines.getBoxProvider(),
    chooseCloud: async (cloud) => (await connected()).machines.setBoxProvider({ cloud }),
  }
}
