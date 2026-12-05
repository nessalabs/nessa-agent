import {
  GuestReaches,
  type GuestReachPorts,
  type GuestReachView,
} from "../application/guest-reach.js"
import { NessaClientConfig } from "../application/client-config.js"
import { StageConfigError } from "../application/stage.js"
import type { ProductConnectOptions } from "../application/options.js"
import { NessaClient } from "./nessa-client.js"

export type GuestReachOptions = {
  /** A session on the organization's gateway, as the teammate. */
  org: NessaClient
  /** A session on the teammate's own gateway, which holds the guest key and bridges. */
  laptop: NessaClient
  /** How the window connects to its own gateway: the bridged sessions open there with the same bearer credential (a browser cookie session has no guest route). */
  connect: Omit<ProductConnectOptions, "auth"> & {
    url: string
    auth?: { credential: string }
  }
  changed(gatewayKey: string, view: GuestReachView<NessaClient> | undefined): void
}

/** Reach every personal gateway an offers read names, through the window's own gateway (`read` after each `share.offers`). */
export function guestReaches(options: GuestReachOptions): GuestReaches<NessaClient> {
  if (options.connect.auth !== undefined && !("credential" in options.connect.auth))
    throw new StageConfigError(
      "guestReaches needs a bearer credential; a browser cookie session has no guest route",
    )
  return new GuestReaches(guestReachPorts(options), options.changed)
}

export function guestReachPorts(
  options: GuestReachOptions,
): GuestReachPorts<NessaClient> {
  const bridged = new NessaClientConfig({
    retry: { maxAttempts: 1 },
    reconnect: { enabled: false },
    requestTimeoutMs: options.connect.config?.requestTimeoutMs,
  })
  return {
    guestKey: async () => (await options.laptop.guest.key()).guestKey,
    attest: (gatewayKey, guestKey) =>
      options.org.org.attestSession({ gatewayKey, guestKey }),
    dial: async (gatewayKey, statement) =>
      (await options.laptop.guest.dial({ gatewayKey, statement })).path,
    hangUp: (gatewayKey) => options.laptop.guest.hangUp({ gatewayKey }),
    open: (path) => {
      const url = new URL(options.connect.url)
      url.pathname = path
      return NessaClient.connect({
        ...options.connect,
        url: url.toString(),
        config: bridged,
      })
    },
    closed: (session) =>
      new Promise((resolve) => {
        session.onClose(resolve)
      }),
    close: (session) => session.close(),
    wait: (ms, signal) =>
      new Promise<void>((resolve, reject) => {
        if (signal.aborted) {
          reject(signal.reason)
          return
        }
        const abort = () => {
          clearTimeout(timer)
          reject(signal.reason)
        }
        const timer = setTimeout(() => {
          signal.removeEventListener("abort", abort)
          resolve()
        }, ms)
        signal.addEventListener("abort", abort, { once: true })
      }),
  }
}
