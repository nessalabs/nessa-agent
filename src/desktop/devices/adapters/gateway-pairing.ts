/**
 * Gateway invitation scope. The ordinary panel keeps its session. An explicit
 * owner token opens a separate, non-reconnecting session to its pinned endpoint;
 * the registry decides Human eligibility when create is called. The view gets
 * only pairing methods, and closes the scope on navigation or its deadline.
 * gateway-pairing.test.ts covers identity, teardown and late-connect boundaries.
 */
import {
  NessaClient,
  NessaClientConfig,
  PairingEnrollee,
  type ClientGroups,
  type PairingApproveResult,
  type PairingCreateParams,
  type PairingCreateResult,
  type PairingOwnerStatus,
  type PairingPendingResult,
  type Stage,
} from "@nessa/client/internal"

export interface GatewayInvitations {
  create(params: PairingCreateParams): Promise<PairingCreateResult>
  pending(): Promise<PairingPendingResult>
  status(invitationId: number[]): Promise<PairingOwnerStatus>
  approve(invitationId: number[], deviceKey: number[]): Promise<PairingApproveResult>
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

type Panel = { readonly calls: PairingCalls; readonly sessionUrl?: string }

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

function closeLateClient(client: NessaClient): void {
  client.close()
}

export function gatewayPairing(options: {
  readonly connected: () => Promise<Panel>
  readonly stage: Stage
  readonly connect: typeof NessaClient.connect
  readonly newId: () => string
  readonly after: GatewayPairing["after"]
}): GatewayPairing {
  return {
    after: options.after,
    async open(token, signal) {
      let privileged: NessaClient | undefined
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
        machines = panel.calls.machines
        if (token !== undefined) {
          const endpoint = panel.sessionUrl
          if (!endpoint) throw new Error("Gateway is reconnecting")
          const expected = await inScope(panel.calls.connection.get(), signal)
          check()
          if (panel.sessionUrl !== endpoint)
            throw new Error("Gateway changed during sign-in; continue again")
          const url = new URL(endpoint)
          if (url.pathname === "/browser/session") url.pathname = "/session"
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
          const actual = await inScope(client.calls.connection.get(), signal)
          check()
          if (
            actual.gatewayId !== expected.gatewayId ||
            actual.organizationId !== expected.organizationId ||
            actual.audienceId !== expected.audienceId
          )
            throw new Error("Owner sign-in reached a different gateway")
          machines = client.calls.machines
        }
        const run = async <T>(
          call: (machines: PairingCalls["machines"]) => Promise<T>,
        ): Promise<T> => {
          check()
          if (!machines) throw new DOMException("Pairing closed", "AbortError")
          return call(machines)
        }
        // No general client or credential reaches React. Do not automatically
        // replay a mutation: a lost answer is resolved with pending/status.
        return {
          close,
          pairing: {
            create: (params) => run((machines) => machines.createPairing(params)),
            pending: () => run((machines) => machines.listPairings()),
            status: (invitationId) =>
              run((machines) => machines.getPairing({ invitationId })),
            approve: (invitationId, deviceKey) =>
              run((machines) => machines.approvePairing({ invitationId, deviceKey })),
            cancel: (invitationId) =>
              run((machines) => machines.cancelPairing({ invitationId })),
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
