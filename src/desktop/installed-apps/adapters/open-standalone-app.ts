import { refusalCode, type PluginReview } from "@nessa/client/internal"
import {
  handInstalledAppCredential,
  installedAppGrants,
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
type HandingGateway = Omit<OpeningGateway, "read">

export function appSignsIn(review: PluginReview): boolean {
  return review.server !== undefined && review.requestedCapabilities.length > 0
}

export function appLendsToEveryChat(review: PluginReview): boolean {
  return review.tools.some((tool) => tool.everywhere)
}

export async function appMayRun(appId: string): Promise<boolean> {
  return (await installedAppGrants(appId)).granted.includes("localCode")
}

function issuedOrNothingAsked(
  gateway: HandingGateway,
  appId: string,
  digest: string,
  requestId: () => string,
) {
  return gateway.issueCredential(appId, requestId(), digest).catch((cause: unknown) => {
    if (refusalCode(cause) === "plugin_requests_nothing") return undefined
    throw cause
  })
}

async function signInWithoutServer(
  gateway: HandingGateway,
  review: PluginReview,
  requestId: () => string,
): Promise<void> {
  if (!review.server && appLendsToEveryChat(review))
    await issuedOrNothingAsked(gateway, review.pluginId, review.digest, requestId)
}

export interface StandaloneAppRunner {
  stopStandaloneApp(appId: string): Promise<void>
  handAppCredential(
    gateway: HandingGateway,
    appId: string,
    pkg: HostAppPackage,
    digest: string,
    requestId: () => string,
  ): Promise<void>
  endAppCredentials(
    gateway: Pick<AppChangeGateway, "revokeCredentials">,
    appId: string,
    requestId: () => string,
  ): Promise<number>
  replaceAppCredential(
    gateway: OpeningGateway,
    appId: string,
    requestId: () => string,
  ): Promise<boolean>
  signInAfterInstall(
    gateway: HandingGateway,
    pkg: HostAppPackage,
    review: PluginReview,
    requestId: () => string,
  ): Promise<void>
  openStandaloneApp(
    gateway: OpeningGateway,
    appId: string,
    requestId: () => string,
  ): Promise<void>
}

export function createStandaloneAppRunner(): StandaloneAppRunner {
  const turns = new Map<string, Promise<unknown>>()
  const owedRunning = new Set<string>()

  function inTurn<Done>(appId: string, work: () => Promise<Done>): Promise<Done> {
    const mine = (turns.get(appId) ?? Promise.resolve()).then(work)
    const settled = mine
      .catch((cause: unknown) => {
        if (cause instanceof GatewayReplacedError) owedRunning.delete(appId)
      })
      .then(() => {
        if (turns.get(appId) === settled) turns.delete(appId)
      })
    turns.set(appId, settled)
    return mine
  }

  async function runsNow(appId: string): Promise<boolean> {
    const running = (await runningInstalledApps()).includes(appId)
    if (running) owedRunning.add(appId)
    return running
  }

  async function stopStandaloneApp(appId: string): Promise<void> {
    const underway = turns.has(appId)
    owedRunning.delete(appId)
    const now = stopInstalledApp(appId)
    const settled = inTurn(appId, async () => {
      await now.catch(() => undefined)
      owedRunning.delete(appId)
      if (underway) await stopInstalledApp(appId)
    })
    await Promise.all([now, settled])
  }

  async function issueAndHand(
    gateway: HandingGateway,
    appId: string,
    pkg: HostAppPackage,
    digest: string,
    requestId: () => string,
  ): Promise<void> {
    gateway.ensureLive?.()
    const issued = await issuedOrNothingAsked(gateway, appId, digest, requestId)
    const running = await runsNow(appId)
    gateway.ensureLive?.()
    if (issued) {
      if (running) await stopInstalledApp(appId)
      gateway.ensureLive?.()
      await placeInstalledApp(appId, pkg, digest)
      gateway.ensureLive?.()
      await handInstalledAppCredential(appId, issued.credential, issued.expiresAtSeconds)
      if (await runsNow(appId)) await stopInstalledApp(appId)
    }
    gateway.ensureLive?.()
    if (owedRunning.has(appId) && (issued || !running))
      await openInstalledApp(appId, pkg, digest)
    owedRunning.delete(appId)
  }

  function handAppCredential(
    gateway: HandingGateway,
    appId: string,
    pkg: HostAppPackage,
    digest: string,
    requestId: () => string,
  ): Promise<void> {
    return inTurn(appId, () => issueAndHand(gateway, appId, pkg, digest, requestId))
  }

  function endAppCredentials(
    gateway: Pick<AppChangeGateway, "revokeCredentials">,
    appId: string,
    requestId: () => string,
  ): Promise<number> {
    return inTurn(appId, () => gateway.revokeCredentials(appId, requestId()))
  }

  function replaceAppCredential(
    gateway: OpeningGateway,
    appId: string,
    requestId: () => string,
  ): Promise<boolean> {
    return inTurn(appId, async () => {
      const { package: pkg, review } = await gateway.read(appId)
      await signInWithoutServer(gateway, review, requestId)
      if (!(await appMayRun(appId))) return
      await runsNow(appId)
      if (appSignsIn(review))
        await issueAndHand(gateway, appId, pkg, review.digest, requestId)
    }).then(
      () => true,
      () => false,
    )
  }

  async function signInAfterInstall(
    gateway: HandingGateway,
    pkg: HostAppPackage,
    review: PluginReview,
    requestId: () => string,
  ): Promise<void> {
    const { pluginId: appId, digest } = review
    try {
      await signInWithoutServer(gateway, review, requestId)
      if (!appSignsIn(review)) return
      if (await appMayRun(appId))
        await handAppCredential(gateway, appId, pkg, digest, requestId)
    } catch (cause) {
      if (cause instanceof GatewayReplacedError) throw cause
      throw new AppNotPlacedError(appId, cause)
    }
  }

  function openStandaloneApp(
    gateway: OpeningGateway,
    appId: string,
    requestId: () => string,
  ): Promise<void> {
    return inTurn(appId, async () => {
      const { package: pkg, review } = await gateway.read(appId)
      await placeInstalledApp(appId, pkg, review.digest)
      if (
        appSignsIn(review) &&
        (await appMayRun(appId)) &&
        !(await runningInstalledApps()).includes(appId)
      ) {
        await issueAndHand(gateway, appId, pkg, review.digest, requestId)
      }
      gateway.ensureLive?.()
      await openInstalledApp(appId, pkg, review.digest)
      owedRunning.delete(appId)
    })
  }

  return {
    stopStandaloneApp,
    handAppCredential,
    endAppCredentials,
    replaceAppCredential,
    signInAfterInstall,
    openStandaloneApp,
  }
}

export const {
  stopStandaloneApp,
  handAppCredential,
  endAppCredentials,
  replaceAppCredential,
  signInAfterInstall,
  openStandaloneApp,
} = createStandaloneAppRunner()
