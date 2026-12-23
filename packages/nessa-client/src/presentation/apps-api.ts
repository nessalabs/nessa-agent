import type { RpcRequester } from "../ports/session-port.js"
import {
  ProductMethod,
  type AppRight,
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
  type AppsRevokeCredentialsResult,
  type AppsSetMountedResult,
  type AppsPermissionsResult,
  type AppsSetPermissionResult,
  type AppsStopResult,
  type AppsTrustedResult,
  type AppsUntrustResult,
  type AppsUpdateResult,
  type InstalledApp,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"
import {
  openAppPackage,
  sendAppPackage,
  sendAppPage,
  type CheckedAppPackage,
} from "./app-packages.js"
import { transferCalls } from "./transfers.js"

/**
 * The apps the person always allows: every MCP server whose app was answered
 * "Always allow this app". Such an app's messages go as the person without a
 * review until it is untrusted here. Trust is kept gateway-wide, so only the
 * owner's own surfaces may read or change it.
 */
export type AppSetupChoice = {
  readonly turnedOff?: readonly AppRight[]
  readonly mountedSidebar?: boolean
}

export type AppUpdateApproval = {
  readonly reviewedDigest: string
  readonly turnedOff?: readonly AppRight[]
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
      readonly turnedOff: readonly AppRight[]
      readonly added: readonly AppRight[]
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
  permissions(appId: string): Promise<AppsPermissionsResult>
  setPermission(
    appId: string,
    permission: AppRight,
    on: boolean,
    requestId: string,
  ): Promise<readonly AppRight[]>
  /**
   * Issue the credential `appId` signs in with. It holds exactly what the
   * installed package requests (`AppReview.requestedCapabilities`), and any
   * credential the app held before is revoked. The secret is answered once.
   */
  issueCredential(
    appId: string,
    requestId: string,
    digest?: string,
  ): Promise<AppsIssueCredentialResult>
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

export function createAppsApi(port: RpcRequester): AppsApi {
  const session = checkedRequests(port)
  const transfers = transferCalls(session)
  const checkedPackage = (answer: unknown) =>
    openAppPackage(transfers, answer as AppsPackageResult)
  return {
    trusted: async () =>
      ((await session.request(ProductMethod.AppsTrusted, {})) as AppsTrustedResult)
        .servers,
    untrust: async (server, requestId) =>
      (
        (await session.request(ProductMethod.AppsUntrust, {
          requestId,
          server,
        })) as AppsUntrustResult
      ).applied,
    starter: async (appId, packageVersion, server) =>
      checkedPackage(
        await session.request(
          ProductMethod.AppsStarter,
          server === undefined
            ? { appId, packageVersion }
            : { appId, packageVersion, server },
        ),
      ),
    pageStarter: async (appId, packageVersion, page) => {
      const pageTransfer = await sendAppPage(transfers, page)
      return checkedPackage(
        await session.request(ProductMethod.AppsStarter, {
          appId,
          packageVersion,
          pageTransfer,
        }),
      )
    },
    review: async (pkg) =>
      (await session.request(ProductMethod.AppsReview, {
        transfer: await sendAppPackage(transfers, pkg),
      })) as AppReview,
    install: async (pkg, reviewedDigest, requestId, setup = {}) =>
      (
        (await session.request(ProductMethod.AppsInstall, {
          requestId,
          transfer: await sendAppPackage(transfers, pkg),
          reviewedDigest,
          ...(setup.turnedOff ? { turnedOff: [...setup.turnedOff] } : {}),
          mountedSidebar: setup.mountedSidebar ?? false,
        })) as AppsInstallResult
      ).app,
    update: async (pkg, requestId, approval) => {
      const answer = (await session.request(
        ProductMethod.AppsUpdate,
        approval === undefined
          ? { requestId, transfer: await sendAppPackage(transfers, pkg) }
          : {
              requestId,
              transfer: await sendAppPackage(transfers, pkg),
              reviewedDigest: approval.reviewedDigest,
              ...(approval.turnedOff ? { turnedOff: [...approval.turnedOff] } : {}),
            },
      )) as AppsUpdateResult
      const { app, review, turnedOff = [], added = [] } = answer
      return app
        ? { kind: "updated", app, review }
        : { kind: "asked", review, turnedOff, added }
    },
    installed: async () =>
      ((await session.request(ProductMethod.AppsInstalled, {})) as AppsInstalledResult)
        .apps,
    read: async (appId) =>
      checkedPackage(await session.request(ProductMethod.AppsRead, { appId })),
    catalogue: async () =>
      ((await session.request(ProductMethod.AppsCatalogue, {})) as AppsCatalogueResult)
        .entries,
    catalogueRead: async (appId, digest) =>
      checkedPackage(
        await session.request(ProductMethod.AppsCatalogueRead, { appId, digest }),
      ),
    uninstall: async (appId, requestId) => {
      await session.request(ProductMethod.AppsUninstall, { requestId, appId })
    },
    approveVersion: async (appId, digest, approval, requestId) =>
      (
        (await session.request(ProductMethod.AppsApproveVersion, {
          requestId,
          appId,
          digest,
          approved: approval.approved,
          ...(approval.approved
            ? { transfer: await sendAppPackage(transfers, approval.package) }
            : {}),
        })) as AppsApproveVersionResult
      ).changed,
    blockSource: async (source, blocked, requestId) =>
      (
        (await session.request(ProductMethod.AppsBlockSource, {
          requestId,
          source,
          blocked,
        })) as AppsBlockSourceResult
      ).ended,
    setMounted: async (appId, sidebar, requestId) => {
      const { app } = (await session.request(ProductMethod.AppsSetMounted, {
        requestId,
        appId,
        sidebar,
      })) as AppsSetMountedResult
      return app
    },
    permissions: async (appId) =>
      (await session.request(ProductMethod.AppsPermissions, {
        appId,
      })) as AppsPermissionsResult,
    setPermission: async (appId, permission, on, requestId) =>
      (
        (await session.request(ProductMethod.AppsSetPermission, {
          requestId,
          appId,
          permission,
          on,
        })) as AppsSetPermissionResult
      ).turnedOff,
    issueCredential: async (appId, requestId, digest) =>
      (await session.request(ProductMethod.AppsIssueCredential, {
        requestId,
        appId,
        ...(digest === undefined ? {} : { digest }),
      })) as AppsIssueCredentialResult,
    revokeCredentials: async (appId, requestId) =>
      (
        (await session.request(ProductMethod.AppsRevokeCredentials, {
          requestId,
          appId,
        })) as AppsRevokeCredentialsResult
      ).revoked,
    stop: async (appId, requestId) =>
      (
        (await session.request(ProductMethod.AppsStop, {
          requestId,
          appId,
        })) as AppsStopResult
      ).stopped,
  }
}
