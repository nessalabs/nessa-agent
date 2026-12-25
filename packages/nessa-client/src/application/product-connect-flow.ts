import { NessaProtocolCompatibilityError } from "./protocol-compatibility-error.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import type { ResolvedProductConnectOptions } from "./resolve-options.js"
import {
  assertProductSessionReady,
  assertSessionChallenge,
} from "../protocol/validate.js"
import {
  ProductEvent,
  ProductMethod,
  type ConnectionReady,
  type ConnectionAuthenticateParams,
  type ConnectionChallenge,
} from "../protocol/product-types.js"
import type { Clock } from "../ports/clock.js"
import type { SessionTransport } from "../ports/session-port.js"

const CHALLENGE_TIMEOUT_MS = 5_000

export function waitForSessionChallenge(
  session: SessionTransport,
  clock: Clock,
): Promise<ConnectionChallenge> {
  return new Promise((resolve, reject) => {
    let settled = false
    const settle = (fn: () => void) => {
      if (settled) return
      settled = true
      stopTimer()
      offEvent()
      offClose()
      fn()
    }
    const stopTimer = clock.after(CHALLENGE_TIMEOUT_MS, () =>
      settle(() => reject(new RetryableConnectError("connection.challenged timeout"))),
    )
    const offEvent = session.onEvent(ProductEvent.ConnectionChallenged, (payload) => {
      try {
        const challenge = assertSessionChallenge(payload)
        settle(() => resolve(challenge))
      } catch (error) {
        settle(() =>
          reject(
            error instanceof Error ? error : new Error("invalid connection.challenged"),
          ),
        )
      }
    })
    const offClose = session.onClose((error) => settle(() => reject(error)))
  })
}

export async function runProductHandshake(
  session: SessionTransport,
  options: ResolvedProductConnectOptions,
  challenge: ConnectionChallenge,
): Promise<ConnectionReady> {
  const minVersion = options.minProtocol ?? 1
  const maxVersion = options.maxProtocol ?? 1
  if (maxVersion < challenge.minVersion || minVersion > challenge.maxVersion) {
    throw new NessaProtocolCompatibilityError(
      minVersion,
      maxVersion,
      challenge.minVersion,
      challenge.maxVersion,
    )
  }
  const authenticate: ConnectionAuthenticateParams = {
    minVersion,
    maxVersion,
    nonce: challenge.nonce,
    credential: options.auth.credential,
    client: { id: options.client.id },
    surface: options.surface,
  }
  const payload = await session.request(
    ProductMethod.ConnectionAuthenticate,
    authenticate,
  )
  return assertProductSessionReady(payload)
}
