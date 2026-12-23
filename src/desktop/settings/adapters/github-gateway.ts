import {
  GithubConnectEnd,
  GithubRefusalCode,
  refusalCode,
  type ClientGroups,
  type GithubConnection,
  type GithubRefusalCode as GithubRefusal,
} from "@nessa/client/internal"
import type { GithubOutcome, GithubView } from "../model/github"

export type GithubCalls = Pick<ClientGroups, "issues">

/** The sign-in, as Settings manages it. */
export interface GithubGateway {
  /** How often the row reads again while a code waits. */
  readonly pollMs: number
  read(): Promise<GithubOutcome>
  connect(): Promise<GithubOutcome>
  cancel(): Promise<GithubOutcome>
  disconnect(): Promise<GithubOutcome>
  liveEvents(enabled: boolean, acceptGaps?: boolean): Promise<GithubOutcome>
}

const refusals: Record<GithubRefusal, string> = {
  [GithubRefusalCode.VaultLocked]: "Unlock Nessa to access your GitHub connection.",
  [GithubRefusalCode.GithubLiveUnavailable]:
    "Couldn't change live GitHub events. Check your connection and the Nessa App's repository permissions, then try again.",
  [GithubRefusalCode.GithubLiveCapacity]:
    "Live events support up to 16 selected repositories. Choose fewer repositories on GitHub and try again.",
  [GithubRefusalCode.GithubNotConfigured]:
    "GitHub sign-in isn't available on this gateway.",
  [GithubRefusalCode.GithubUnreachable]:
    "Couldn't reach GitHub. Check the connection and try again.",
  [GithubRefusalCode.GithubNotConnected]: "Connect GitHub first, then try again.",
  [GithubRefusalCode.GithubRejected]:
    "GitHub refused the Nessa app. Update Nessa and try again.",
  [GithubRefusalCode.GithubStorageUnavailable]:
    "Couldn't remove the sign-in. It is still in use; try again.",
  [GithubRefusalCode.GithubAuditUnavailable]:
    "Couldn't keep a record of the change. Try again.",
  [GithubRefusalCode.Forbidden]:
    "This window isn't allowed to change the GitHub sign-in.",
  [GithubRefusalCode.Unauthorized]:
    "This window isn't allowed to change the GitHub sign-in.",
  [GithubRefusalCode.InvalidRequest]: "The gateway didn't understand the request.",
  [GithubRefusalCode.TemporarilyUnavailable]: "The gateway is busy. Try again.",
}

/** Why the last sign-in ended, one sentence each. */
const endedBecause: Record<GithubConnectEnd, string> = {
  [GithubConnectEnd.Expired]:
    "The code expired before it was entered. Connect again for a new one.",
  [GithubConnectEnd.Denied]: "The sign-in was declined on GitHub.",
  [GithubConnectEnd.Cancelled]: "The sign-in was cancelled.",
  [GithubConnectEnd.Rejected]:
    "GitHub refused the Nessa app. Update Nessa and try again.",
  [GithubConnectEnd.Unreachable]:
    "Couldn't reach GitHub. Check the connection and try again.",
  [GithubConnectEnd.StoreUnavailable]: "The sign-in couldn't be saved. Connect again.",
  [GithubConnectEnd.AuditUnavailable]:
    "The sign-in couldn't be recorded, so it wasn't kept. Connect again.",
}

/** Said after why it ended, when that end is not on the gateway's record. */
const unrecorded = "Nessa couldn't record this in its audit log."

const unanswered = "The gateway didn't answer. Try again."

/** The model's view of one answer. */
export function viewOf(connection: GithubConnection): GithubView {
  switch (connection.state) {
    case "connected":
      return {
        kind: "connected",
        accountId: connection.account?.id ?? 0,
        login: connection.account?.login ?? "",
        liveEvents: connection.liveEvents,
        ...(connection.unrecorded ? { unrecorded } : {}),
        installUrl: connection.installUrl,
      }
    case "connecting":
      return {
        kind: "connecting",
        userCode: connection.code?.userCode ?? "",
        verificationUri: connection.code?.verificationUri ?? "",
        expiresInSeconds: connection.code?.expiresInSeconds ?? 0,
        installUrl: connection.installUrl,
      }
    case "signed_out":
      return {
        kind: "signedOut",
        ended:
          [
            connection.last ? endedBecause[connection.last] : undefined,
            connection.unrecorded ? unrecorded : undefined,
          ]
            .filter(Boolean)
            .join(" ") || undefined,
        installUrl: connection.installUrl,
      }
  }
}

function failed(cause: unknown): GithubOutcome {
  const code = refusalCode(cause)
  return {
    ok: false,
    sentence:
      code !== undefined && Object.hasOwn(refusals, code)
        ? refusals[code as GithubRefusal]
        : unanswered,
  }
}

export function githubGateway(options: {
  connected: () => Promise<GithubCalls>
  pollMs?: number
}): GithubGateway {
  const ask = async (
    call: (issues: GithubCalls["issues"]) => Promise<GithubConnection>,
  ): Promise<GithubOutcome> => {
    try {
      const { issues } = await options.connected()
      return { ok: true, view: viewOf(await call(issues)) }
    } catch (cause) {
      return failed(cause)
    }
  }
  return {
    pollMs: options.pollMs ?? 2_000,
    read: () => ask((issues) => issues.getGithubStatus()),
    connect: () => ask((issues) => issues.connectGithub()),
    cancel: () => ask((issues) => issues.cancelGithubConnect()),
    disconnect: () => ask((issues) => issues.disconnectGithub()),
    liveEvents: (enabled, acceptGaps = false) =>
      ask((issues) => issues.setGithubLiveEvents({ enabled, acceptGaps })),
  }
}
