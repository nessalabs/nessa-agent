import { NessaRpcError } from "../ports/rpc-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import {
  ProductMethod,
  CloudErrorCode,
  CloudBoxErrorCode,
  type Cloud,
  type CloudChoice,
  type CloudBoxesListResult,
  type CloudBoxResult,
  type CloudBoxSummary,
  type CloudBoxCreateParams,
  type CloudBoxCreateResult,
  type CloudBoxWakeResult,
  type CloudBoxDeleteResult,
  type CloudBoxRemoveParams,
  type CloudBoxRemoveResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** Persistent cloud gateway VM lifecycle operations. */
export type CloudBoxesApi = {
  /** Every box that was not removed yet, whatever became of its machine, and
   * what else the connected cloud accounts have: `otherMachines` are machines
   * Nessa can't tell whose they are, `unread` the clouds that could not be
   * listed the last time. */
  list(): Promise<CloudBoxesListResult>
  /** Provision and bootstrap the persistent cloud gateway VM named by
   * `params.boxId`, a UUID the caller chooses. Asking again with the same
   * `boxId` resumes that creation instead of making a second VM, so a caller
   * whose answer was lost, or whose enrollment failed, asks again. Returns
   * the box summary and an enrollment credential its gateway issued. */
  create(params: CloudBoxCreateParams): Promise<CloudBoxCreateResult>
  /** Find or make the person's box on `cloud`: the newest one the gateway
   * holds being made or made is created again under its own id (resumed, or
   * enrolled again); with none, a new one named Cloud box is made. Nothing is
   * deleted. Answers as `create` does. */
  ensure(cloud: Cloud): Promise<CloudBoxCreateResult>
  /** Wake a sleeping cloud gateway VM and return its current endpoint URL.
   * Which gateway answers there is checked from its own handshake. */
  wake(boxId: string): Promise<CloudBoxWakeResult>
  /** Stop an idle cloud gateway VM without losing its persistent disk. */
  sleep(boxId: string): Promise<CloudBoxSummary>
  /** Rename a persistent cloud gateway VM. */
  rename(boxId: string, name: string): Promise<CloudBoxSummary>
  /** Permanently destroy a persistent cloud gateway VM and its disk.
   * `deleted` is false while its cloud still has it: the box then stays on
   * the list as `removing`, and the gateway asks its cloud again by itself. */
  delete(boxId: string): Promise<CloudBoxDeleteResult>
  /** Take a box off the list without touching its machine, which may go on
   * costing money. Only for a box whose own cloud account is not the one
   * connected. */
  remove(params: CloudBoxRemoveParams): Promise<CloudBoxRemoveResult>
}

/** Which cloud new thread VMs are made on, plus persistent cloud gateway VM
 * orchestration (`boxes`). */
export type CloudApi = {
  /** The cloud new thread VMs are made on. */
  read(): Promise<CloudChoice>
  /** Make new thread VMs on `cloud`, which must be connected. The choice is
   * recorded with who made it before it is saved. */
  choose(cloud: Cloud): Promise<CloudChoice>
  /** Manage persistent cloud gateway VMs (`cloud.boxes.*`). */
  readonly boxes: CloudBoxesApi
}

/** Redacted cloud choice failure. */
export class NessaCloudError extends Error {
  /** A recognized gateway refusal, or undefined for an unclassified failure. */
  readonly refusal: CloudErrorCode | undefined
  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(CloudErrorCode).find((value) => value === code)
    super(
      refusal ? `Cloud choice refused (${refusal})` : "Cloud choice unavailable",
      code === undefined ? undefined : { cause },
    )
    this.name = "NessaCloudError"
    this.refusal = refusal
  }
}

/** Redacted persistent cloud gateway VM lifecycle failure. */
export class NessaCloudBoxError extends Error {
  /** A recognized gateway refusal, or undefined for an unclassified failure. */
  readonly refusal: CloudBoxErrorCode | undefined
  /** Whether the gateway said that nothing was changed. False means unknown. */
  readonly changedNothing: boolean
  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(CloudBoxErrorCode).find((value) => value === code)
    super(
      refusal ? `Cloud box refused (${refusal})` : "Cloud box operation unavailable",
      code === undefined ? undefined : { cause },
    )
    this.name = "NessaCloudBoxError"
    this.refusal = refusal
    this.changedNothing = cause instanceof NessaRpcError && cause.applied === "no"
  }
}

export function createCloudApi(port: RpcRequester): CloudApi {
  const session = checkedRequests(port)
  const callChoice = async (method: string, params: Record<string, unknown>) => {
    try {
      return (await session.request(method, params)) as CloudChoice
    } catch (cause) {
      throw new NessaCloudError(cause)
    }
  }
  const callBox = async <T>(
    method: string,
    params: Record<string, unknown>,
  ): Promise<T> => {
    try {
      return (await session.request(method, params)) as T
    } catch (cause) {
      throw new NessaCloudBoxError(cause)
    }
  }

  const boxes: CloudBoxesApi = {
    list: () => callBox(ProductMethod.CloudBoxesList, {}),
    create: (params) => callBox(ProductMethod.CloudBoxesCreate, { ...params }),
    ensure: (cloud) => callBox(ProductMethod.CloudBoxesEnsure, { cloud }),
    wake: (boxId) => callBox(ProductMethod.CloudBoxesWake, { boxId }),
    sleep: async (boxId) =>
      (await callBox<CloudBoxResult>(ProductMethod.CloudBoxesSleep, { boxId })).cloudBox,
    rename: async (boxId, name) =>
      (
        await callBox<CloudBoxResult>(ProductMethod.CloudBoxesRename, {
          boxId,
          name,
        })
      ).cloudBox,
    delete: (boxId) => callBox(ProductMethod.CloudBoxesDelete, { boxId }),
    remove: (params) => callBox(ProductMethod.CloudBoxesRemove, { ...params }),
  }

  return {
    read: () => callChoice(ProductMethod.CloudRead, {}),
    choose: (cloud) => callChoice(ProductMethod.CloudChoose, { cloud }),
    boxes,
  }
}
