import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  type AppPackage,
  type AppReview,
  type AppServerRuntime,
  type AppsInstallResult,
  type AppsInstalledResult,
  type AppsIssueCredentialResult,
  type AppsPackageResult,
  type AppsRevokeCredentialsResult,
  type AppsStopResult,
  type AppsTrustedResult,
  type AppsUninstallResult,
  type AppsUntrustResult,
  type InstalledApp,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The apps the person always allows: every MCP server whose app was answered
 * "Always allow this app". Such an app's messages go as the person without a
 * review until it is untrusted here. Trust is kept gateway-wide, so only the
 * owner's own surfaces may read or change it.
 */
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
   * HTML document of at most 44 KiB, and what the gateway's verifier found
   * in it. Nothing is installed or kept.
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
   * was shown and approved. The gateway verifies the bytes again; a package
   * whose digest differs is refused `app_review_stale` and nothing is kept.
   */
  install(
    pkg: AppPackage,
    reviewedDigest: string,
    requestId: string,
  ): Promise<InstalledApp>
  /**
   * Every installed app, in identity order, with how many conversations it
   * keeps and runs when they could be counted. Empty means none is
   * installed.
   */
  installed(): Promise<readonly InstalledApp[]>
  /** One installed app's verified package, to render it. */
  read(appId: string): Promise<CheckedAppPackage>
  /**
   * Remove one installed app and every file it holds; other apps are
   * untouched. Its credentials are revoked first.
   */
  uninstall(appId: string, requestId: string): Promise<void>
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
        await session.request(
          ProductMethod.AppsStarter,
          server === undefined
            ? { appId, packageVersion }
            : { appId, packageVersion, server },
        ),
      ),
    pageStarter: async (appId, packageVersion, page) =>
      checkedPackage(
        await session.request(ProductMethod.AppsStarter, { appId, packageVersion, page }),
      ),
    review: async (pkg) =>
      (await session.request(ProductMethod.AppsReview, {
        package: pkg,
      })) as CheckedAppPackage["review"],
    install: async (pkg, reviewedDigest, requestId) =>
      installedApp(
        echoed(
          (await session.request(ProductMethod.AppsInstall, {
            requestId,
            package: pkg,
            reviewedDigest,
          })) as AppsInstallResult,
          requestId,
          undefined,
          "Invalid app install response",
        ).app,
      ),
    installed: async () =>
      (
        (await session.request(ProductMethod.AppsInstalled, {})) as AppsInstalledResult
      ).apps.map(installedApp),
    read: async (appId) => {
      const checked = checkedPackage(
        await session.request(ProductMethod.AppsRead, { appId }),
      )
      if (checked.review.appId !== appId) throw new Error("Invalid app read response")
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

function checkedPackage(value: unknown): CheckedAppPackage {
  return value as AppsPackageResult
}
