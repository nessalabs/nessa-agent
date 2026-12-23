import { NessaComputeError } from "../application/compute-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import {
  ProductMethod,
  type ComputeAccounts,
  type ComputeAddresses,
  type ComputeCloudParams,
  type ComputeConnectParams,
  type ComputeDisconnectParams,
  type ComputeGroup,
  type ComputeGroupParams,
  type ComputeGroups,
  type ComputeJobParams,
  type ComputeJobRead,
  type ComputeOffers,
  type ComputePrices,
  type ComputeReadJobParams,
  type ComputeRunParams,
  type ComputeRunResult,
  type ComputeStartJobParams,
  type ComputeStartParams,
  type ComputeStopResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type ComputeApi = {
  accounts(): Promise<ComputeAccounts>
  connect(params: ComputeConnectParams): Promise<ComputeAccounts>
  disconnect(params: ComputeDisconnectParams): Promise<ComputeAccounts>
  offers(params: ComputeCloudParams): Promise<ComputeOffers>
  prices(): Promise<ComputePrices>
  groups(params: ComputeCloudParams): Promise<ComputeGroups>
  group(params: ComputeGroupParams): Promise<ComputeGroup>
  start(params: ComputeStartParams): Promise<ComputeGroup>
  stop(params: ComputeGroupParams): Promise<ComputeStopResult>
  addresses(params: ComputeGroupParams): Promise<ComputeAddresses>
  run(params: ComputeRunParams): Promise<ComputeRunResult>
  startJob(params: ComputeStartJobParams): Promise<void>
  readJob(params: ComputeReadJobParams): Promise<ComputeJobRead>
  stopJob(params: ComputeJobParams): Promise<void>
}

export function createComputeApi(port: RpcRequester): ComputeApi {
  const session = checkedRequests(port)
  async function call<T>(method: string, params: object = {}): Promise<T> {
    try {
      return (await session.request(method, { ...params })) as T
    } catch (cause) {
      throw new NessaComputeError(method, cause)
    }
  }
  return {
    accounts: () => call(ProductMethod.ComputeAccounts),
    connect: (params) => call(ProductMethod.ComputeConnect, params),
    disconnect: (params) => call(ProductMethod.ComputeDisconnect, params),
    offers: (params) => call(ProductMethod.ComputeOffers, params),
    prices: () => call(ProductMethod.ComputePrices),
    groups: (params) => call(ProductMethod.ComputeGroups, params),
    group: (params) => call(ProductMethod.ComputeGroup, params),
    start: (params) => call(ProductMethod.ComputeStart, params),
    stop: (params) => call(ProductMethod.ComputeStop, params),
    addresses: (params) => call(ProductMethod.ComputeAddresses, params),
    run: (params) => call(ProductMethod.ComputeRun, params),
    startJob: async (params) => {
      await call(ProductMethod.ComputeStartJob, params)
    },
    readJob: (params) => call(ProductMethod.ComputeReadJob, params),
    stopJob: async (params) => {
      await call(ProductMethod.ComputeStopJob, params)
    },
  }
}
