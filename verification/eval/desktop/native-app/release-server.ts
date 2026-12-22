import { createReadStream, statSync } from "node:fs"
import { createServer } from "node:http"
import { pipeline } from "node:stream"
import { requestedPath } from "../../../../scripts/desktop/request-target.mjs"
import { releaseManifest } from "../../../../scripts/desktop/updater-manifest.mjs"
import {
  UPDATE_MANIFEST,
  UPDATE_PACKAGE,
  VERSION_QUESTION,
} from "../../src/native-app.ts"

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
          url: UPDATE_PACKAGE.href,
        },
      },
      published: new Date(release.publishedAt).toISOString(),
    }),
  )
  const checkedBy: string[] = []
  let downloads = 0
  const server = createServer((request, response) => {
    const path = requestedPath(request.url, UPDATE_MANIFEST.origin)
    release.asked?.(path ?? "an unreadable path")
    if (path === UPDATE_MANIFEST.pathname) {
      const running = new URL(
        request.url ?? "/",
        UPDATE_MANIFEST.origin,
      ).searchParams.get(VERSION_QUESTION)
      checkedBy.push(running ?? "unnamed")
      response.writeHead(200, { "content-type": "application/json" }).end(manifest)
      return
    }
    if (path === UPDATE_PACKAGE.pathname) downloads += 1
    if (path === UPDATE_PACKAGE.pathname && release.package) {
      response.writeHead(200, {
        "content-type": "application/octet-stream",
        "content-length": statSync(release.package).size,
      })
      pipeline(createReadStream(release.package), response, () => {})
      return
    }
    response.writeHead(404).end()
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(Number(UPDATE_MANIFEST.port), "127.0.0.1", resolve)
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
