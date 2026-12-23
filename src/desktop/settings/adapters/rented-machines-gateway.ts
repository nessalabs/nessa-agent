import {
  ComputeRefusalCode,
  refusalCode,
  type ClientGroups,
  type ComputeAccounts,
  type ComputeCloud,
  type ComputeConnectParams,
  type ComputeDisconnectParams,
  type ComputeGroupParams,
  type ComputeGroups,
} from "@nessa/client/internal"
import type { Refused } from "../model/rented-machines"

export type Told<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly refused: Refused }

export interface RentedMachinesGateway {
  accounts(): Promise<Told<ComputeAccounts>>
  connect(params: ComputeConnectParams): Promise<Told<unknown>>
  disconnect(params: ComputeDisconnectParams): Promise<Told<unknown>>
  groups(cloud: ComputeCloud): Promise<Told<ComputeGroups>>
  stop(params: ComputeGroupParams): Promise<Told<unknown>>
}

const known = Object.values(ComputeRefusalCode)

function refusedBy(cause: unknown): Refused {
  const refusal = known.find((code) => code === refusalCode(cause))
  if (refusal === undefined) return {}
  return { refusal, reason: cause instanceof Error ? cause.message : undefined }
}

export function rentedMachinesGateway(
  connected: () => Promise<Pick<ClientGroups, "machines">>,
): RentedMachinesGateway {
  const ask = async <T>(
    call: (machines: ClientGroups["machines"]) => Promise<T>,
  ): Promise<Told<T>> => {
    try {
      return { ok: true, value: await call((await connected()).machines) }
    } catch (cause) {
      return { ok: false, refused: refusedBy(cause) }
    }
  }
  return {
    accounts: () => ask((machines) => machines.listComputeAccounts()),
    connect: (params) => ask((machines) => machines.connectComputeAccount(params)),
    disconnect: (params) => ask((machines) => machines.disconnectComputeAccount(params)),
    groups: (cloud) => ask((machines) => machines.listComputeGroups({ cloud })),
    stop: (params) => ask((machines) => machines.stopComputeGroup(params)),
  }
}
