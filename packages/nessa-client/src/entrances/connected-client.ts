import type { ConnectionState } from "../application/managed-session.js"
import type { NessaClientConnectOptions } from "../application/options.js"
import { clientChat, type ClientChat } from "../application/client-chat.js"
import { clientFiles, type ClientFiles } from "../application/client-files.js"
import { docEvents, type DocEvents } from "../application/doc-events.js"
import type { EventHandler, NessaClientEvents } from "../application/events.js"
import { createAppRelayApi, type AppRelayApi } from "../presentation/app-relay-api.js"
import { clientFollows, type ClientFollows } from "../presentation/client-follows.js"
import { clientGroups, type ClientGroups } from "../presentation/client-groups.js"
import {
  createSubscriptionApi,
  type SubscriptionApi,
} from "../presentation/subscription-api.js"
import {
  openThreadSubscription,
  type ThreadSubscribeOptions,
  type ThreadSubscription,
} from "../presentation/thread-subscription.js"
import type { ProductSessionReady } from "../protocol/product-types.js"
import { systemClock } from "../transport/system-clock.js"
import { establishManagedSession } from "./session.js"

type Established = Awaited<ReturnType<typeof establishManagedSession>>

export type ConnectedClient = ClientGroups &
  ClientFollows & {
    readonly chat: ClientChat
    readonly files: ClientFiles
    readonly connectionState: ConnectionState
    onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
    onClose(handler: (error: Error) => void): () => void
    subscribe(
      sessionId: string,
      options?: ThreadSubscribeOptions,
    ): Promise<ThreadSubscription>
    close(): void
  }

export type WindowClient = ConnectedClient & {
  readonly productSession: ProductSessionReady
  readonly sessionUrl: string | undefined
  readonly subscriptions: SubscriptionApi
  readonly docs: DocEvents
  readonly appRelay: AppRelayApi
  on<K extends keyof NessaClientEvents>(event: K, handler: EventHandler<K>): () => void
}

type Table = Readonly<Record<string, object>>

const together = <Groups extends Table, Follows extends Table>(
  groups: Groups,
  follows: Follows,
) =>
  Object.fromEntries(
    Object.entries(groups).map(([name, calls]) => [
      name,
      Object.hasOwn(follows, name)
        ? Object.freeze({ ...calls, ...follows[name] })
        : calls,
    ]),
  ) as Groups & Follows

function parts({
  managed,
  requester,
  follower,
  upload,
  resources,
  requestTimeoutMs,
}: Established) {
  const subscriptions = createSubscriptionApi(managed)
  return {
    subscriptions,
    shared: {
      ...together(clientGroups(requester), clientFollows(follower)),
      chat: clientChat(requester, requestTimeoutMs),
      files: clientFiles({
        upload,
        resources,
        readRange: (range, options) => requester.request("artifact.read", range, options),
        clock: systemClock,
      }),
      onConnectionStateChange: (handler: (state: ConnectionState) => void) =>
        managed.onState(handler),
      onClose: (handler: (error: Error) => void) => managed.onClose(handler),
      subscribe: (sessionId: string, options?: ThreadSubscribeOptions) =>
        openThreadSubscription(subscriptions, sessionId, options),
      close: () => managed.close(),
    },
  }
}

/** Connect and authenticate, then answer with every call by topic. Needs a credential, or a
 * source for one, and a URL outside the `dev` stage.
 * @param options - Caller metadata, credentials, and optional connection tuning.
 * @returns The groups, such as `sessions` and `projects`, and the connection's state.
 * @throws StageConfigError for invalid options, NessaProtocolCompatibilityError for
 * incompatible versions, or an RPC/transport error when setup fails. */
export async function connectClient(
  options: NessaClientConnectOptions,
): Promise<ConnectedClient> {
  const established = await establishManagedSession(options)
  return Object.freeze({
    ...parts(established).shared,
    get connectionState() {
      return established.managed.state
    },
  })
}

export async function connectWindow(
  options: NessaClientConnectOptions,
): Promise<WindowClient> {
  const established = await establishManagedSession(options)
  const { managed } = established
  const { shared, subscriptions } = parts(established)
  return Object.freeze({
    ...shared,
    subscriptions,
    docs: docEvents(managed),
    appRelay: createAppRelayApi(managed),
    on: <K extends keyof NessaClientEvents>(event: K, handler: EventHandler<K>) =>
      managed.onEvent(event, handler as (payload: unknown) => void),
    get connectionState() {
      return managed.state
    },
    get sessionUrl() {
      return managed.url
    },
    get productSession() {
      if (!managed.ready) throw new Error("session is not connected")
      return managed.ready
    },
  })
}
