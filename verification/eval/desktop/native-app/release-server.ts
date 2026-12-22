import { createReadStream, statSync } from "node:fs"
import { createServer } from "node:http"
import { requestedPath } from "../../../../scripts/desktop/request-target.mjs"
import { releaseManifest } from "../../../../scripts/desktop/updater-manifest.mjs"
import { NATIVE_UPDATE_PORT, VERSION_QUESTION } from "../../src/native-app.ts"

const PACKAGE = "/release"

export const RELEASE_ORIGIN = `http://127.0.0.1:${NATIVE_UPDATE_PORT}`

export type ReleaseServer = {
  readonly checkedBy: readonly string[]
  readonly downloads: () => number
  close(): Promise<void>
}

export async function serveRelease(release: {
  readonly version: string
  readonly target: string
  readonly package: string | undefined
  readonly signature: string
  readonly publishedAt: number
  readonly asked?: (path: string) => void
}): Promise<ReleaseServer> {
  const manifest = JSON.stringify(
    releaseManifest({
      version: release.version,
      notes: "A local release.",
      platforms: {
        [release.target]: {
          signature: release.signature,
          url: `${RELEASE_ORIGIN}${PACKAGE}`,
        },
      },
      published: new Date(release.publishedAt).toISOString(),
    }),
  )
  const checkedBy: string[] = []
  let downloads = 0
  const server = createServer((request, response) => {
    const path = requestedPath(request.url, RELEASE_ORIGIN)
    release.asked?.(path ?? "an unreadable path")
    if (path === "/latest.json") {
      const running = new URL(request.url ?? "/", RELEASE_ORIGIN).searchParams.get(
        VERSION_QUESTION,
      )
      checkedBy.push(running ?? "unnamed")
      response.writeHead(200, { "content-type": "application/json" }).end(manifest)
      return
    }
    if (path === PACKAGE) downloads += 1
    if (path === PACKAGE && release.package) {
      response.writeHead(200, {
        "content-type": "application/octet-stream",
        "content-length": statSync(release.package).size,
      })
      createReadStream(release.package).pipe(response)
      return
    }
    response.writeHead(404).end()
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(NATIVE_UPDATE_PORT, "127.0.0.1", resolve)
  })
  return {
    checkedBy,
    downloads: () => downloads,
    close: () =>
      new Promise((resolve) => {
        server.close(() => resolve())
        server.closeAllConnections()
      }),
  }
}
