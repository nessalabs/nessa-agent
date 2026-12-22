import { NessaRpcError, type AppReview } from "@nessa/client"
import {
  handInstalledAppCredential,
  installedAppGrants,
  installedAppHasCredential,
  openInstalledApp,
  placeInstalledApp,
  runningInstalledApps,
  stopInstalledApp,
  type HostAppPackage,
} from "../../../host"
import {
  AppNotPlacedError,
  GatewayReplacedError,
  type AppChangeGateway,
} from "./installed-apps-gateway"

type OpeningGateway = Pick<AppChangeGateway, "read" | "issueCredential"> &
  Partial<Pick<AppChangeGateway, "ensureLive">>

export function appSignsIn(review: AppReview): boolean {
  return review.server !== undefined && review.requestedCapabilities.length > 0
}

export async function appMayRun(appId: string): Promise<boolean> {
  return (await installedAppGrants(appId)).granted.includes("localCode")
}

export async function handAppCredential(
  gateway: Omit<OpeningGateway, "read">,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
): Promise<void> {
  gateway.ensureLive?.()
  const issued = await gateway
    .issueCredential(appId, requestId())
    .catch((cause: unknown) => {
      if (cause instanceof NessaRpcError && cause.code === "app_requests_nothing")
        return undefined
      throw cause
    })
  if (issued === undefined) return
  await handInstalledAppCredential(appId, issued.credential, issued.expiresAt)
  const running = await runningInstalledApps()
  gateway.ensureLive?.()
  if (running.includes(appId)) {
    await stopInstalledApp(appId)
    gateway.ensureLive?.()
    await openInstalledApp(appId, pkg, digest)
  }
}

export async function signInAfterInstall(
  gateway: Omit<OpeningGateway, "read">,
  pkg: HostAppPackage,
  review: AppReview,
  requestId: () => string,
): Promise<void> {
  if (!appSignsIn(review)) return
  const { appId, digest } = review
  try {
    if (await appMayRun(appId))
      await handAppCredential(gateway, appId, pkg, digest, requestId)
  } catch (cause) {
    if (cause instanceof GatewayReplacedError) throw cause
    throw new AppNotPlacedError(appId, cause)
  }
}

export async function openStandaloneApp(
  gateway: OpeningGateway,
  appId: string,
  requestId: () => string,
): Promise<void> {
  const { package: pkg, review } = await gateway.read(appId)
  await placeInstalledApp(appId, pkg, review.digest)
  if (
    appSignsIn(review) &&
    (await appMayRun(appId)) &&
    !(await installedAppHasCredential(appId)) &&
    !(await runningInstalledApps()).includes(appId)
  ) {
    await handAppCredential(gateway, appId, pkg, review.digest, requestId)
  }
  gateway.ensureLive?.()
  await openInstalledApp(appId, pkg, review.digest)
}
