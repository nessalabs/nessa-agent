import {
  CloudBoxErrorCode,
  NessaRpcError,
  Refusal,
  refusalAmong,
  refusalCode,
} from "@nessa/client/internal"
import type { CloudBoxesLifecyclePort } from "./gateway-registry-adapter"

const listed = refusalAmong(CloudBoxErrorCode)

const refusalIn = (error: unknown): CloudBoxErrorCode | undefined =>
  refusalCode(error) === "not_supported"
    ? CloudBoxErrorCode.BoxProviderNotConnected
    : listed(error)

export class CloudBoxRefused extends Error {
  readonly changedNothing: boolean

  constructor(
    readonly refusal: CloudBoxErrorCode,
    cause: unknown,
  ) {
    super(`Cloud box refused (${refusal})`, { cause })
    this.name = "CloudBoxRefused"
    this.changedNothing =
      (cause instanceof Refusal || cause instanceof NessaRpcError) &&
      cause.applied === "no"
  }
}

async function heard<T>(ask: () => Promise<T>): Promise<T> {
  try {
    return await ask()
  } catch (error) {
    const refusal = refusalIn(error)
    throw refusal === undefined ? error : new CloudBoxRefused(refusal, error)
  }
}

export function namingRefusals(port: CloudBoxesLifecyclePort): CloudBoxesLifecyclePort {
  return {
    ensure: (cloud) => heard(() => port.ensure(cloud)),
    tryAgain: (box) => heard(() => port.tryAgain(box)),
    list: () => heard(() => port.list()),
    takeOffTheList: (boxId) => heard(() => port.takeOffTheList(boxId)),
    wake: (boxId) => heard(() => port.wake(boxId)),
    state: (boxId) => heard(() => port.state(boxId)),
    sleep: (boxId) => heard(() => port.sleep(boxId)),
    delete: (boxId) => heard(() => port.delete(boxId)),
  }
}
