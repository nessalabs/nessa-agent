/**
 * Gateway invitation scope. The ordinary panel keeps its session. An explicit
 * owner token opens a separate, non-reconnecting session to its pinned endpoint;
 * the registry decides Human eligibility when create is called. The view gets
 * only pairing methods, and closes the scope on navigation or its deadline.
 * gateway-pairing.test.ts covers identity, teardown and late-connect boundaries.
 */
import {
  NessaClientConfig,
  PairingEnrollee,
  type ClientGroups,
  type PairingsApproveResult,
  type PairingsCreateParams,
  type PairingsCreateResult,
  type PairingOwnerStatus,
  type PairingsListResult,
  type Stage,
  type connectWindow,
  type WindowClient,
} from "@nessa/client/internal"

export interface GatewayInvitations {
  create(params: PairingsCreateParams): Promise<PairingsCreateResult>
  pending(): Promise<PairingsListResult>
  status(invitationId: number[]): Promise<PairingOwnerStatus>
  approve(invitationId: number[], deviceKey: number[]): Promise<PairingsApproveResult>
  cancel(invitationId: number[]): Promise<PairingOwnerStatus>
}

type PairingCalls = Pick<ClientGroups, "machines" | "connection">

export interface PairingScope {
  readonly pairing: GatewayInvitations
  close(): void
}

export interface GatewayPairing {
  readonly after: (ms: number, run: () => void) => () => void
  open(token: string | undefined, signal: AbortSignal): Promise<PairingScope>
}

type Panel = PairingCalls & { readonly sessionUrl?: string }

/** Abandon this scope's wait without cancelling work owned by the shared panel.
 * A connection this scope owns is retired if it arrives after cancellation. */
function inScope<T>(
  pending: Promise<T>,
  signal: AbortSignal,
  retireLate?: (value: T) => void,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const abort = () => {
      signal.removeEventListener("abort", abort)
      reject(new DOMException("Pairing closed", "AbortError"))
    }
    pending.then(
      (value) => {
        signal.removeEventListener("abort", abort)
        if (signal.aborted) {
          retireLate?.(value)
          abort()
        } else resolve(value)
      },
      (error: unknown) => {
        signal.removeEventListener("abort", abort)
        reject(error)
      },
    )
    if (signal.aborted) abort()
    else signal.addEventListener("abort", abort, { once: true })
  })
}

function closeLateClient(client: WindowClient): void {
  client.close()
}

export function gatewayPairing(options: {
  readonly connected: () => Promise<Panel>
  readonly stage: Stage
  readonly connect: typeof connectWindow
  readonly newId: () => string
  readonly after: GatewayPairing["after"]
}): GatewayPairing {
  return {
    after: options.after,
    async open(token, signal) {
      let privileged: WindowClient | undefined
      let machines: PairingCalls["machines"] | undefined
      const close = () => {
        machines = undefined
        signal.removeEventListener("abort", close)
        privileged?.close()
        privileged = undefined
      }
      signal.addEventListener("abort", close, { once: true })
      const check = () => {
        if (signal.aborted) throw new DOMException("Pairing closed", "AbortError")
      }
      try {
        check()
        const panel = await inScope(options.connected(), signal)
        check()
        machines = panel.machines
        if (token !== undefined) {
          const endpoint = panel.sessionUrl
          if (!endpoint) throw new Error("Gateway is reconnecting")
          const expected = await inScope(panel.connection.get(), signal)
          check()
          if (panel.sessionUrl !== endpoint)
            throw new Error("Gateway changed during sign-in; continue again")
          const url = new URL(endpoint)
          if (url.pathname === "/browser/session") url.pathname = "/connection"
          const client = await inScope(
            options.connect({
              profile: "product",
              stage: options.stage,
              url: url.toString(),
              auth: { credential: token },
              role: "surface",
              surface: { kind: "desktop", instance: options.newId() },
              client: { id: "nessa-pairing", version: "0.1.0", platform: "browser" },
              config: new NessaClientConfig({
                retry: { maxAttempts: 1 },
                reconnect: { enabled: false },
              }),
            }),
            signal,
            closeLateClient,
          )
          // An abort while connect was pending cannot close a client not yet
          // returned. Retire that late result before exposing any command.
          privileged = client
          check()
          const actual = await inScope(client.connection.get(), signal)
          check()
          if (
            actual.gatewayId !== expected.gatewayId ||
            actual.organizationId !== expected.organizationId ||
            actual.audienceId !== expected.audienceId
          )
            throw new Error("Owner sign-in reached a different gateway")
          machines = client.machines
        }
        const run = async <T>(
          call: (machines: PairingCalls["machines"]) => Promise<T>,
        ): Promise<T> => {
          check()
          if (!machines) throw new DOMException("Pairing closed", "AbortError")
          return call(machines)
        }
        return {
          close,
          pairing: {
            create: (params) =>
              run((machines) => machines.createPairing(params, { signal })),
            pending: () => run((machines) => machines.listPairings({}, { signal })),
            status: (invitationId) =>
              run((machines) => machines.getPairing({ invitationId }, { signal })),
            approve: (invitationId, deviceKey) =>
              run((machines) =>
                machines.approvePairing({ invitationId, deviceKey }, { signal }),
              ),
            cancel: (invitationId) =>
              run((machines) => machines.cancelPairing({ invitationId }, { signal })),
          },
        }
      } catch (error) {
        close()
        throw error
      }
    },
  }
}

/** True and false are both explicit creation choices, never status fallbacks. */
export function gatewayInvitation(samePerson: boolean) {
  return { enrollee: PairingEnrollee.Gateway, samePerson }
}
