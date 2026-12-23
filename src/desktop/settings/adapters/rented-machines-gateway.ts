import {
  NessaComputeError,
  type ComputeAccounts,
  type ComputeApi,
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

function refusedBy(cause: unknown): Refused {
  if (!(cause instanceof NessaComputeError) || cause.refusal === undefined) return {}
  const reason = cause.cause instanceof Error ? cause.cause.message : undefined
  return { refusal: cause.refusal, reason }
}

export function rentedMachinesGateway(
  connected: () => Promise<{ readonly compute: ComputeApi }>,
): RentedMachinesGateway {
  const ask = async <T>(call: (compute: ComputeApi) => Promise<T>): Promise<Told<T>> => {
    try {
      return { ok: true, value: await call((await connected()).compute) }
    } catch (cause) {
      return { ok: false, refused: refusedBy(cause) }
    }
  }
  return {
    accounts: () => ask((compute) => compute.accounts()),
    connect: (params) => ask((compute) => compute.connect(params)),
    disconnect: (params) => ask((compute) => compute.disconnect(params)),
    groups: (cloud) => ask((compute) => compute.groups({ cloud })),
    stop: (params) => ask((compute) => compute.stop(params)),
  }
}
