import { isLoopbackWebSocketUrl } from "../domain/loopback-url.js"
import { NessaClientConfig } from "./client-config.js"
import type { NessaClientConnectOptions, ProductConnectOptions } from "./options.js"
import { StageConfigError, stageAllowsDefaultUrl, type Stage } from "../domain/stage.js"

export type ResolvedProductConnectOptions = ProductConnectOptions & {
  auth: { credential: string }
  config: NessaClientConfig
  stage: Stage
  url: string
  profile: "product"
}
export type ResolvedConnectOptions = ResolvedProductConnectOptions

const BROWSER_ROUTE = "/browser/session"
export const VISITOR_ROUTE = "/visitor/session"

function productUrl(url: string): string {
  const parsed = new URL(url)
  const path = parsed.pathname.replace(/\/$/, "")
  parsed.pathname =
    path === BROWSER_ROUTE || path === VISITOR_ROUTE || path.endsWith("/connection")
      ? path
      : `${path}/connection`
  return parsed.toString()
}

/**
 * Validate stage/URL policy and resolve defaults. Product credentials are always
 * loaded before resolution.
 * Non-dev requires an explicit URL. Non-loopback connections require wss in every stage.
 */
export function resolveConnectOptions(
  options: NessaClientConnectOptions,
  defaultUrl: string,
): ResolvedConnectOptions {
  const config = options.config ?? new NessaClientConfig()
  const stage: Stage = options.stage ?? "dev"

  const url = options.url ?? (stageAllowsDefaultUrl(stage) ? defaultUrl : undefined)
  if (!url) {
    throw new StageConfigError(
      `url is required for the ${stage} stage (dev may omit it and use ${defaultUrl})`,
    )
  }

  const loopback = isLoopbackWebSocketUrl(url)

  if (!loopback && new URL(url).protocol !== "wss:") {
    throw new StageConfigError(`non-loopback ${stage} urls must use wss: (got ${url})`)
  }

  {
    const cookie = options.auth && "browserCookie" in options.auth
    if (cookie && new URL(url).pathname !== BROWSER_ROUTE)
      throw new StageConfigError(`Browser sessions use ${BROWSER_ROUTE}`)
    const credential =
      options.auth && "credential" in options.auth
        ? options.auth.credential
        : cookie
          ? ""
          : undefined
    const credentialBytes = new TextEncoder().encode(credential ?? "").byteLength
    if (
      credential === undefined ||
      (!cookie && credentialBytes === 0) ||
      credentialBytes > 16 * 1024
    ) {
      throw new StageConfigError(
        "auth.credential must contain 1 to 16384 bytes for product sessions",
      )
    }
    return {
      ...options,
      profile: "product",
      stage,
      url: productUrl(url),
      auth: { credential },
      config,
    }
  }
}
