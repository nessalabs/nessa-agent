import { createServer } from "node:http"
import { bodyOf, oauthRotating } from "./fake-oauth-rotating.mjs"

export const SLACK_DECISION_HEADER = "x-nessa-decision"

export async function startFakeSlack({ accessTtl = 3600 } = {}) {
  const oauth = oauthRotating({
    clientId: "slack_client",
    clientSecret: "slack_secret",
    accessTtl,
  })
  const calls = []
  const server = createServer(async (request, response) => {
    const url = new URL(request.url ?? "/", "http://fake")
    const send = (status, body) => {
      response.writeHead(status, { "content-type": "application/json" })
      response.end(JSON.stringify(body))
    }
    if (request.method === "GET" && url.pathname === "/oauth/v2/authorize") {
      const location = oauth.authorize(url)
      if (!location) return send(400, { ok: false, error: "invalid_request" })
      response.writeHead(302, { location })
      response.end()
      return
    }
    if (request.method === "POST" && url.pathname === "/api/oauth.v2.access") {
      const form = await bodyOf(request).catch(() => null)
      if (!form) return send(400, { ok: false, error: "invalid_request" })
      const [status, body] = oauth.exchange(form)
      send(status, body)
      return
    }
    if (request.method === "POST" && url.pathname.startsWith("/api/")) {
      const method = url.pathname.slice("/api/".length)
      const body = await bodyOf(request).catch(() => ({}))
      const checked = oauth.check(request.headers.authorization)
      calls.push({
        method,
        account: checked.account,
        error: checked.error,
        fingerprint: checked.fingerprint,
        decision: request.headers[SLACK_DECISION_HEADER] ?? null,
        body,
      })
      if (checked.error) return send(200, { ok: false, error: checked.error })
      if (method === "auth.test")
        return send(200, { ok: true, user_id: checked.account, team_id: "T_FAKE" })
      if (method === "chat.postMessage")
        return send(200, {
          ok: true,
          channel: body.channel ?? "C_FAKE",
          ts: `${calls.length}.000100`,
        })
      return send(200, { ok: false, error: "unknown_method" })
    }
    send(404, { ok: false, error: "not_found" })
  })
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
  const url = `http://127.0.0.1:${server.address().port}`
  return {
    url,
    authorizeUrl: `${url}/oauth/v2/authorize`,
    tokenUrl: `${url}/api/oauth.v2.access`,
    apiUrl: `${url}/api`,
    clientId: oauth.clientId,
    clientSecret: oauth.clientSecret,
    consentAs: oauth.consentAs,
    expire: oauth.expire,
    issue: oauth.issue,
    calls: () => calls.map((call) => ({ ...call })),
    refreshes: () => [...oauth.log.refreshes],
    reuses: () => [...oauth.log.reuses],
    authorizations: () => [...oauth.log.authorizations],
    close: () =>
      new Promise((resolve) => {
        server.closeAllConnections?.()
        server.close(() => resolve())
      }),
  }
}
