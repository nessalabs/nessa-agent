import type { RpcRequester } from "../application/session-port.js"
import {
  bounds,
  ProductMethod,
  type AppCapability,
  type AppCatalogueEntry,
  type AppPackage,
  type AppReview,
  type AppServerRuntime,
  type AppsApproveVersionResult,
  type AppsBlockSourceResult,
  type AppsCatalogueResult,
  type AppsInstallResult,
  type AppsInstalledResult,
  type AppsIssueCredentialResult,
  type AppsPackageResult,
  type AppsPermissionsResult,
  type AppsRevokeCredentialsResult,
  type AppsSetMountedResult,
  type AppsSetPermissionResult,
  type AppsStopResult,
  type AppsTransferBeginResult,
  type AppsTransferWriteResult,
  type AppsTrustedResult,
  type AppsUninstallResult,
  type AppsUntrustResult,
  type AppsUpdateResult,
  type InstalledApp,
} from "../generated/product.js"
import { checkedShape } from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"
import { fromBase64, readTransfer, sha256 } from "./transfers.js"

/**
 * The apps the person always allows: every MCP server whose app was answered
 * "Always allow this app". Such an app's messages go as the person without a
 * review until it is untrusted here. Trust is kept gateway-wide, so only the
 * owner's own surfaces may read or change it.
 */
export type AppPermissions = {
  readonly requested: readonly AppCapability[]
  readonly turnedOff: readonly AppCapability[]
}

export type AppSetupChoice = {
  readonly turnedOff?: readonly AppCapability[]
  readonly mountedSidebar?: boolean
}

export type AppUpdateApproval = {
  readonly reviewedDigest: string
  readonly turnedOff: readonly AppCapability[]
}

export type AppVersionApproval =
  { readonly approved: true; readonly package: AppPackage } | { readonly approved: false }

export type AppUpdate =
  | {
      readonly kind: "updated"
      readonly app: InstalledApp
      readonly review: AppReview
    }
  | {
      readonly kind: "asked"
      readonly review: AppReview
      readonly turnedOff: readonly AppCapability[]
    }

export type AppsApi = {
  /** The servers whose apps are always allowed, in name order. */
  trusted(): Promise<readonly string[]>
  /**
   * Stop always allowing `server`'s app: its next message is reviewed again.
   * Answers whether it was always allowed.
   */
  untrust(server: string, requestId: string): Promise<boolean>
  /**
   * The starter app package for a new app, and what the gateway's verifier
   * found in it. Nothing is installed or kept. With `server`, a dynamic app:
   * a page and a program that runtime runs, which starts chats in Nessa
   * through `@nessa/client`; without, a static page.
   */
  starter(
    appId: string,
    packageVersion: string,
    server?: AppServerRuntime,
  ): Promise<CheckedAppPackage>
  /**
   * The app package for a static app whose page is `page`, base64 of an
   * HTML document, and what the gateway's verifier found in it. The page goes
   * to the gateway in parts (`apps.transferWrite`), so it may be as large as
   * the package profile allows. Nothing is installed or kept.
   */
  pageStarter(
    appId: string,
    packageVersion: string,
    page: string,
  ): Promise<CheckedAppPackage>
  /** What the gateway's verifier finds in `pkg`. Nothing is installed or kept. */
  review(pkg: AppPackage): Promise<AppReview>
  /**
   * Install `pkg`, only if its digest is `reviewedDigest`, the one the owner
   * was shown and approved. The package goes to the gateway in parts, and the
   * gateway verifies the bytes again; a package whose digest differs is
   * refused `app_review_stale` and nothing is kept.
   */
  install(
    pkg: AppPackage,
    reviewedDigest: string,
    requestId: string,
    setup?: AppSetupChoice,
  ): Promise<InstalledApp>
  update(
    pkg: AppPackage,
    requestId: string,
    approval?: AppUpdateApproval,
  ): Promise<AppUpdate>
  /**
   * Every installed app, in identity order, with how many conversations it
   * keeps and runs when they could be counted. Empty means none is
   * installed.
   */
  installed(): Promise<readonly InstalledApp[]>
  /** One installed app's verified package, to render it. */
  read(appId: string): Promise<CheckedAppPackage>
  catalogue(): Promise<readonly AppCatalogueEntry[]>
  catalogueRead(appId: string, digest: string): Promise<CheckedAppPackage>
  /**
   * Remove one installed app and every file it holds; other apps are
   * untouched. Its credentials are revoked first.
   */
  uninstall(appId: string, requestId: string): Promise<void>
  approveVersion(
    appId: string,
    digest: string,
    approval: AppVersionApproval,
    requestId: string,
  ): Promise<boolean>
  blockSource(
    source: string,
    blocked: boolean,
    requestId: string,
  ): Promise<readonly string[]>
  setMounted(appId: string, sidebar: boolean, requestId: string): Promise<InstalledApp>
  permissions(appId: string): Promise<AppPermissions>
  setPermission(
    appId: string,
    permission: AppCapability,
    on: boolean,
    requestId: string,
  ): Promise<readonly AppCapability[]>
  /**
   * Issue the credential `appId` signs in with. It holds exactly what the
   * installed package requests (`AppReview.requestedCapabilities`), and any
   * credential the app held before is revoked. The secret is answered once.
   */
  issueCredential(appId: string, requestId: string): Promise<AppsIssueCredentialResult>
  /**
   * Revoke every credential issued to `appId`, then stop what it left
   * running; how many credentials were live.
   */
  revokeCredentials(appId: string, requestId: string): Promise<number>
  /**
   * Stop every running conversation `appId` started; how many. Each ends
   * stopped. The app keeps its credential and may start more.
   */
  stop(appId: string, requestId: string): Promise<number>
}

/** A package and what the gateway's verifier found in it. */
export type CheckedAppPackage = {
  readonly package: AppPackage
  readonly review: AppReview
}

export function createAppsApi(port: RpcRequester): AppsApi {
  const session = checkedRequests(port)
  /** The gateway answers for the request it was sent: an answer naming another is not this one's. */
  const echoed = <T extends { requestId: string; appId?: string }>(
    answer: T,
    requestId: string,
    appId: string | undefined,
    invalid: string,
  ): T => {
    if (answer.requestId !== requestId || (appId !== undefined && answer.appId !== appId))
      throw new Error(invalid)
    return answer
  }
  return {
    trusted: async () =>
      ((await session.request(ProductMethod.AppsTrusted, {})) as AppsTrustedResult)
        .servers,
    untrust: async (server, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsUntrust, {
          requestId,
          server,
        })) as AppsUntrustResult,
        requestId,
        undefined,
        "Invalid untrust app response",
      ).applied,
    starter: async (appId, packageVersion, server) =>
      checkedPackage(
        session,
        await session.request(
          ProductMethod.AppsStarter,
          server === undefined
            ? { appId, packageVersion }
            : { appId, packageVersion, server },
        ),
      ),
    pageStarter: async (appId, packageVersion, page) => {
      const pageTransfer = await sendTransfer(session, fromBase64(page))
      return checkedPackage(
        session,
        await session.request(ProductMethod.AppsStarter, {
          appId,
          packageVersion,
          pageTransfer,
        }),
      )
    },
    review: async (pkg) =>
      (await session.request(ProductMethod.AppsReview, {
        transfer: await sendTransfer(session, packageBytes(pkg)),
      })) as AppReview,
    install: async (pkg, reviewedDigest, requestId, setup = {}) =>
      installedApp(
        echoed(
          (await session.request(ProductMethod.AppsInstall, {
            requestId,
            transfer: await sendTransfer(session, packageBytes(pkg)),
            reviewedDigest,
            turnedOff: [...(setup.turnedOff ?? [])],
            mountedSidebar: setup.mountedSidebar ?? false,
          })) as AppsInstallResult,
          requestId,
          undefined,
          "Invalid app install response",
        ).app,
      ),
    update: async (pkg, requestId, approval) => {
      const answer = echoed(
        (await session.request(
          ProductMethod.AppsUpdate,
          approval === undefined
            ? { requestId, transfer: await sendTransfer(session, packageBytes(pkg)) }
            : {
                requestId,
                transfer: await sendTransfer(session, packageBytes(pkg)),
                reviewedDigest: approval.reviewedDigest,
                turnedOff: [...approval.turnedOff],
              },
        )) as AppsUpdateResult,
        requestId,
        undefined,
        "Invalid app update response",
      )
      return appUpdate(answer, approval)
    },
    installed: async () =>
      (
        (await session.request(ProductMethod.AppsInstalled, {})) as AppsInstalledResult
      ).apps.map(installedApp),
    read: async (appId) => {
      const checked = await checkedPackage(
        session,
        await session.request(ProductMethod.AppsRead, { appId }),
      )
      if (checked.review.appId !== appId) throw new Error("Invalid app read response")
      return checked
    },
    catalogue: async () =>
      ((await session.request(ProductMethod.AppsCatalogue, {})) as AppsCatalogueResult)
        .entries,
    catalogueRead: async (appId, digest) => {
      const checked = await checkedPackage(
        session,
        await session.request(ProductMethod.AppsCatalogueRead, { appId, digest }),
      )
      if (checked.review.appId !== appId || checked.review.digest !== digest)
        throw new Error("Invalid app catalogue read response")
      return checked
    },
    uninstall: async (appId, requestId) => {
      echoed(
        (await session.request(ProductMethod.AppsUninstall, {
          requestId,
          appId,
        })) as AppsUninstallResult,
        requestId,
        appId,
        "Invalid app uninstall response",
      )
    },
    approveVersion: async (appId, digest, approval, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsApproveVersion, {
          requestId,
          appId,
          digest,
          approved: approval.approved,
          ...(approval.approved
            ? { transfer: await sendTransfer(session, packageBytes(approval.package)) }
            : {}),
        })) as AppsApproveVersionResult,
        requestId,
        undefined,
        "Invalid app approval response",
      ).changed,
    blockSource: async (source, blocked, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsBlockSource, {
          requestId,
          source,
          blocked,
        })) as AppsBlockSourceResult,
        requestId,
        undefined,
        "Invalid app source block response",
      ).ended,
    setMounted: async (appId, sidebar, requestId) => {
      const answer = echoed(
        (await session.request(ProductMethod.AppsSetMounted, {
          requestId,
          appId,
          sidebar,
        })) as AppsSetMountedResult,
        requestId,
        undefined,
        "Invalid app mount response",
      )
      if (
        answer.app.appId !== appId ||
        (answer.app.mountedSidebar ?? false) !== sidebar
      ) {
        throw new Error("Invalid app mount response")
      }
      return installedApp(answer.app)
    },
    permissions: async (appId) => {
      const answer = (await session.request(ProductMethod.AppsPermissions, {
        appId,
      })) as AppsPermissionsResult
      if (
        answer.appId !== appId ||
        answer.turnedOff.some((name) => !answer.requested.includes(name))
      )
        throw new Error("Invalid app permissions response")
      return { requested: answer.requested, turnedOff: answer.turnedOff }
    },
    setPermission: async (appId, permission, on, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsSetPermission, {
          requestId,
          appId,
          permission,
          on,
        })) as AppsSetPermissionResult,
        requestId,
        undefined,
        "Invalid app permission response",
      ).turnedOff,
    issueCredential: async (appId, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsIssueCredential, {
          requestId,
          appId,
        })) as AppsIssueCredentialResult,
        requestId,
        appId,
        "Invalid app credential response",
      ),
    revokeCredentials: async (appId, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsRevokeCredentials, {
          requestId,
          appId,
        })) as AppsRevokeCredentialsResult,
        requestId,
        appId,
        "Invalid app credential revoke response",
      ).revoked,
    stop: async (appId, requestId) =>
      echoed(
        (await session.request(ProductMethod.AppsStop, {
          requestId,
          appId,
        })) as AppsStopResult,
        requestId,
        appId,
        "Invalid app stop response",
      ).stopped,
  }
}

/** What the schema cannot say about an installed app: its activity is answered whole or not at all, absent when it could not be counted. */
function installedApp(app: InstalledApp): InstalledApp {
  if ((app.conversations === undefined) !== (app.running === undefined))
    throw new Error("Invalid installed app")
  return app
}

function appUpdate(
  answer: AppsUpdateResult,
  approval: AppUpdateApproval | undefined,
): AppUpdate {
  const { app, review, turnedOff } = answer
  if (app && !turnedOff && app.appId === review.appId && app.digest === review.digest)
    return { kind: "updated", app: installedApp(app), review }
  if (!app && turnedOff && approval === undefined)
    return { kind: "asked", review, turnedOff }
  throw new Error("Invalid app update response")
}

/**
 * A checked package as the gateway answered it: inline, or held as a
 * transfer of its JSON, read back in parts and checked against its size,
 * SHA-256 and the schema's AppPackage first. Exactly one of the two is there.
 */
async function checkedPackage(
  session: RpcRequester,
  value: unknown,
): Promise<CheckedAppPackage> {
  const { package: inline, transfer, review } = value as AppsPackageResult
  if (inline && !transfer) return { package: inline, review }
  if (inline || !transfer) throw new Error("Invalid app package response")
  const bytes = await readTransfer(session, transfer, ProductMethod.AppsTransferRead)
  let parsed: unknown
  try {
    parsed = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes))
  } catch {
    throw new Error("Invalid app package response")
  }
  return {
    package: checkedShape("apps.transferRead", parsed, "AppPackage") as AppPackage,
    review,
  }
}

/** The most bytes one part of a transfer carries, as the schema publishes it. */
export const APP_TRANSFER_PART_BYTES = bounds.maxAppTransferPartBytes

/** A package as a transfer carries it: its JSON. */
function packageBytes(pkg: AppPackage): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify(pkg))
}

/**
 * Send `bytes` to the gateway in order, part by part, and answer the
 * transfer's id once the last part completed it. Each answer must say the
 * gateway took exactly this part.
 */
async function sendTransfer(
  session: RpcRequester,
  bytes: Uint8Array<ArrayBuffer>,
): Promise<string> {
  const { transferId } = (await session.request(ProductMethod.AppsTransferBegin, {
    size: bytes.length,
    digest: await sha256(bytes),
  })) as AppsTransferBeginResult
  let offset = 0
  do {
    const part = bytes.subarray(offset, offset + APP_TRANSFER_PART_BYTES)
    const last = offset + part.length === bytes.length
    const written = (await session.request(ProductMethod.AppsTransferWrite, {
      transferId,
      offset,
      data: toBase64(part),
      last,
    })) as AppsTransferWriteResult
    offset += part.length
    if (written.received !== offset || written.complete !== last)
      throw new Error("Invalid app transfer response")
  } while (offset < bytes.length)
  return transferId
}

function toBase64(bytes: Uint8Array): string {
  let binary = ""
  for (let index = 0; index < bytes.length; index += 0x8000)
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000))
  return btoa(binary)
}
