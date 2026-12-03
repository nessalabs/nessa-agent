import type { HostKind } from "../../host/features"

/**
 * Where the window's workspace comes from, by the host it runs in and what
 * the page was opened with:
 *
 * An explicit sample configuration (validated by the environment adapter)
 * selects the sample on native hosts too; a browser page's own `?gateway` or
 * `?seeded` still wins, so a verification run is never the sample by an
 * exported variable. Otherwise:
 *
 * - `host`: the desktop app. The host serves the window the local gateway's
 *   endpoint and the panel's surface credential once its startup of the
 *   gateway is ready, as a reader that never starts one (`GatewayReader`,
 *   #419).
 * - `browser`: a page opened with `?gateway`, over the gateway session this
 *   origin signed in to: the window a gateway serves at `/` (it sends `/` to
 *   `/?gateway`), or a browser preview. The window signs in only by spending
 *   the one-time code a sign-in link carries (`#login=<code>`, from
 *   `nessa service login-code`); otherwise sign in through the panel's
 *   browser surface on the same origin. When that session ends the window
 *   cannot reach the gateway until it signs in again.
 * - `sample`: any other browser page — the in-memory sample, which is what
 *   the verification fixtures open.
 * - `seeded`: a browser page whose query names a seeded run (`?seeded`),
 *   the in-memory measurement workspace. `?gateway` wins, so that page is
 *   never a seeded run.
 */
export type WorkspaceBackend = "host" | "browser" | "sample" | "seeded"

export function workspaceBackend(
  host: HostKind,
  search: string,
  sample = false,
): WorkspaceBackend {
  const params = new URLSearchParams(search)
  if (host === "browser" && params.has("gateway")) return "browser"
  if (host === "browser" && params.has("seeded")) return "seeded"
  if (sample || host === "browser") return "sample"
  return "host"
}
