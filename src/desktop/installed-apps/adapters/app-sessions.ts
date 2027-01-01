import {
  ConnectionCloseReason,
  NessaConnectionClosedError,
  pageSessionClosed,
  refusalCode,
  type AppRelayApi,
  type AppFollowTold,
  type ConnectionState,
  type OpenedFeed,
  type LiveFeeds,
} from "@nessa/client/internal"
import {
  issueAllowsNothing,
  issueEnds,
  shareStep,
  unsharedSession,
  type ShareEvent,
  type ShareNews,
  type ShareState,
} from "../model/app-session-share"
import type { InstalledAppsGateway } from "./installed-apps-gateway"

export interface AppSessionClient {
  readonly appRelay: AppRelayApi
  readonly live: LiveFeeds
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
  onClose(handler: (error: Error) => void): () => void
  close(): void
}

export type ConnectApp = (credential: string) => Promise<AppSessionClient>

export interface HolderFollowTold {
  readonly type: "followTold"
  readonly name: string
  readonly ended: boolean
  readonly payload: object
}

export type SessionNews = ShareNews | HolderFollowTold

export interface AppSessions {
  want(appId: string, holder: string, tell: (news: SessionNews) => void): void
  release(appId: string, holder: string): boolean
  call(...asked: [appId: string, ...Parameters<AppRelayApi["call"]>]): Promise<unknown>
  openFeed(appId: string, ...asked: Parameters<LiveFeeds["open"]>): OpenedFeed
}

export class AppSessionClosed extends Error {
  readonly code = pageSessionClosed
}

const betweenHolderAndName = "."

export const followIdOf = (holder: string, name: string): string =>
  `${holder}${betweenHolderAndName}${name}`

const isRevoked = (error: Error): boolean =>
  error instanceof NessaConnectionClosedError
    ? error.closeReason === ConnectionCloseReason.CredentialRevoked
    : refusalCode(error) === "not_signed_in"

interface Shared {
  state: ShareState
  open: { readonly epoch: number; readonly client: AppSessionClient } | undefined
  readonly tells: Map<string, (news: SessionNews) => void>
}

export function appSessions({
  gateway,
  connect,
  requestId,
}: {
  readonly gateway: Pick<InstalledAppsGateway, "issueCredential">
  readonly connect: ConnectApp
  readonly requestId: () => string
}): AppSessions {
  const apps = new Map<string, Shared>()

  const sharedOf = (appId: string): Shared => {
    const found = apps.get(appId)
    if (found) return found
    const made: Shared = { state: unsharedSession, open: undefined, tells: new Map() }
    apps.set(appId, made)
    return made
  }

  const pass = (appId: string, { ended, payload }: AppFollowTold) => {
    const { followId, ...rest } = payload
    const at = followId.indexOf(betweenHolderAndName)
    const tell = at < 0 ? undefined : sharedOf(appId).tells.get(followId.slice(0, at))
    tell?.({ type: "followTold", name: followId.slice(at + 1), ended, payload: rest })
  }

  const run = (appId: string, event: ShareEvent) => {
    const shared = sharedOf(appId)
    const [next, effects] = shareStep(shared.state, event)
    shared.state = next
    if (event.type === "closed" && shared.open?.epoch === event.epoch) {
      shared.open = undefined
    }
    for (const effect of effects) {
      if (effect.kind === "open") {
        void gateway
          .issueCredential(appId, requestId())
          .then((issued) => connect(issued.credential))
          .then(
            (client) => {
              shared.open = { epoch: effect.epoch, client }
              client.appRelay.onFollowTold((told) => {
                if (shared.open?.client === client) pass(appId, told)
              })
              client.onClose((error) =>
                run(appId, {
                  type: "closed",
                  epoch: effect.epoch,
                  revoked: isRevoked(error),
                }),
              )
              const follow = ({ status }: ConnectionState) => {
                if (status === "connected")
                  run(appId, { type: "opened", epoch: effect.epoch })
                else if (status === "reconnecting")
                  run(appId, { type: "dropped", epoch: effect.epoch })
              }
              client.onConnectionStateChange(follow)
              follow(client.connectionState)
            },
            (cause: unknown) =>
              run(appId, {
                type: "refused",
                epoch: effect.epoch,
                ended: issueEnds(refusalCode(cause)),
                allowsNothing: issueAllowsNothing(refusalCode(cause)),
              }),
          )
      } else if (effect.kind === "close") {
        if (shared.open?.epoch === effect.epoch) {
          const { client } = shared.open
          shared.open = undefined
          client.close()
        }
      } else {
        shared.tells.get(effect.holder)?.(effect.news)
      }
    }
  }

  return {
    want: (appId, holder, tell) => {
      sharedOf(appId).tells.set(holder, tell)
      run(appId, { type: "want", holder })
    },
    release: (appId, holder) => {
      const before = sharedOf(appId).state.phase
      run(appId, { type: "release", holder })
      sharedOf(appId).tells.delete(holder)
      return before !== "none" && sharedOf(appId).state.phase === "none"
    },
    call: async (appId, ...asked) => {
      const shared = sharedOf(appId)
      if (shared.state.phase !== "open" || !shared.open) throw new AppSessionClosed()
      return shared.open.client.appRelay.call(...asked)
    },
    openFeed: (appId, ticket, reader) => {
      const { open } = sharedOf(appId)
      if (open) return open.client.live.open(ticket, reader)
      queueMicrotask(() => reader.ended?.("lost"))
      return { close: () => {} }
    },
  }
}
