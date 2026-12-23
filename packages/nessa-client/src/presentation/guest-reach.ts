import {
  GuestReaches,
  type GuestReachPorts,
  type GuestReachView,
} from "../application/guest-reach.js"
import { NessaClientConfig } from "../application/client-config.js"
import { StageConfigError } from "../domain/stage.js"
import type { ProductConnectOptions } from "../application/options.js"
import type { CredentialSource } from "../ports/credential-source.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import type { ClientGroups } from "./client-groups.js"

/** How long a bridged session waits for the window's credential before the reach tries again. */
export const GUEST_CREDENTIAL_MS = 15_000

export type Connect<Client> = (options: ProductConnectOptions) => Promise<Client>

export type GuestReachOptions<
  Client extends { close(): void; onClose(handler: (error: Error) => void): () => void },
> = {
  /** A session on the organization's gateway, as the teammate. */
  org: { readonly organization: Pick<ClientGroups["organization"], "attestGuest"> }
  /** A session on the teammate's own gateway, which holds the guest key and bridges. */
  laptop: {
    readonly sharing: Pick<
      ClientGroups["sharing"],
      "getGuestKey" | "dialGuest" | "hangUpGuest"
    >
  }
  /** How the window connects to its own gateway: the bridged sessions open there with the same bearer credential (a browser cookie session has no guest route). */
  connect: Omit<ProductConnectOptions, "auth"> & {
    url: string
    auth?: { credential: string }
  }
  changed(gatewayKey: string, view: GuestReachView<Client> | undefined): void
}

/** Reach every personal gateway an offers read names, through the window's own gateway (`read` after each `share.offers`). */
export function guestReaches<
  Client extends { close(): void; onClose(handler: (error: Error) => void): () => void },
>(options: GuestReachOptions<Client>, connect: Connect<Client>): GuestReaches<Client> {
  if (options.connect.auth !== undefined && !("credential" in options.connect.auth))
    throw new StageConfigError(
      "guestReaches needs a bearer credential; a browser cookie session has no guest route",
    )
  return new GuestReaches(guestReachPorts(options, connect), options.changed)
}

export function guestReachPorts<
  Client extends { close(): void; onClose(handler: (error: Error) => void): () => void },
>(options: GuestReachOptions<Client>, connect: Connect<Client>): GuestReachPorts<Client> {
  const bridged = new NessaClientConfig({
    retry: { maxAttempts: 1 },
    reconnect: { enabled: false },
    requestTimeoutMs: options.connect.config?.requestTimeoutMs,
  })
  return {
    guestKey: async () => (await options.laptop.sharing.getGuestKey()).guestKey,
    attest: (gatewayKey, guestKey) =>
      options.org.organization.attestGuest({ gatewayKey, guestKey }),
    dial: async (gatewayKey, statement) =>
      (await options.laptop.sharing.dialGuest({ gatewayKey, statement })).path,
    hangUp: async (gatewayKey) => {
      await options.laptop.sharing.hangUpGuest({ gatewayKey })
    },
    open: (path, signal) => {
      const url = new URL(options.connect.url)
      url.pathname = path
      const credentialSource = options.connect.credentialSource
      return untilAborted(
        () =>
          connect({
            ...options.connect,
            ...(credentialSource
              ? {
                  credentialSource: boundedCredential(
                    credentialSource,
                    GUEST_CREDENTIAL_MS,
                  ),
                }
              : {}),
            url: url.toString(),
            config: bridged,
          }),
        (session) => session.close(),
        signal,
      )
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

/**
 * A session opened under `signal`: refused at once when already aborted,
 * refused when aborted while opening, and closed if it opens after that.
 */
export function untilAborted<S>(
  open: () => Promise<S>,
  close: (session: S) => unknown,
  signal: AbortSignal,
): Promise<S> {
  if (signal.aborted) return Promise.reject(signal.reason)
  return new Promise<S>((resolve, reject) => {
    const abort = () => reject(signal.reason)
    signal.addEventListener("abort", abort, { once: true })
    open().then(
      (session) => {
        signal.removeEventListener("abort", abort)
        if (signal.aborted) {
          void Promise.resolve(close(session)).catch(() => {})
          return
        }
        resolve(session)
      },
      (error: unknown) => {
        signal.removeEventListener("abort", abort)
        reject(error)
      },
    )
  })
}

/** A credential source that gives up after `ms`, so the reach tries again. */
export function boundedCredential(
  source: CredentialSource,
  ms: number,
): CredentialSource {
  return {
    load: (context) =>
      new Promise<string>((resolve, reject) => {
        const timer = setTimeout(
          () =>
            reject(
              new RetryableConnectError(
                "The window's credential did not load in time for a bridged session.",
              ),
            ),
          ms,
        )
        source.load(context).then(
          (credential) => {
            clearTimeout(timer)
            resolve(credential)
          },
          (error: unknown) => {
            clearTimeout(timer)
            reject(error)
          },
        )
      }),
  }
}
