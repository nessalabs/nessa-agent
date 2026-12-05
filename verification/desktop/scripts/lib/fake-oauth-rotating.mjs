import { createHash, randomBytes } from "node:crypto"
import { createServer } from "node:http"
import { fingerprint } from "./fake-model-provider.mjs"

const token = (kind) => `${kind}_${randomBytes(12).toString("hex")}`

async function bodyOf(request) {
  const parts = []
  for await (const part of request) parts.push(part)
  const text = Buffer.concat(parts).toString("utf8")
  if ((request.headers["content-type"] ?? "").includes("application/json"))
    return JSON.parse(text || "{}")
  return Object.fromEntries(new URLSearchParams(text))
}

export function oauthRotating({
  clientId = "client_rotating",
  clientSecret = "secret_rotating",
  accessTtl = 3600,
  now = Date.now,
} = {}) {
  const codes = new Map()
  const access = new Map()
  const refresh = new Map()
  const log = { authorizations: [], refreshes: [], reuses: [], codes: [] }
  let pendingAccount = null

  const issue = (account) => {
    const pair = {
      access: token("xoxe.xoxp"),
      refresh: token("xoxe"),
      expiresAt: now() + accessTtl * 1000,
    }
    access.set(pair.access, { account, expiresAt: pair.expiresAt })
    refresh.set(pair.refresh, { account, used: false })
    return pair
  }
  const shaped = (pair) => ({
    ok: true,
    access_token: pair.access,
    refresh_token: pair.refresh,
    token_type: "bearer",
    expires_in: Math.max(0, Math.round((pair.expiresAt - now()) / 1000)),
  })

  return {
    clientId,
    clientSecret,
    consentAs(account) {
      pendingAccount = account
    },
    authorize(url) {
      const params = url.searchParams
      if (!URL.canParse(params.get("redirect_uri") ?? "")) return null
      const account = pendingAccount ?? "default"
      const code = token("code")
      codes.set(code, {
        account,
        challenge: params.get("code_challenge"),
        method: params.get("code_challenge_method"),
        redirect: params.get("redirect_uri"),
        used: false,
      })
      log.authorizations.push({
        account,
        prompt: params.get("prompt"),
        state: params.get("state"),
        redirect: params.get("redirect_uri"),
      })
      const target = new URL(params.get("redirect_uri"))
      target.searchParams.set("code", code)
      if (params.has("state")) target.searchParams.set("state", params.get("state"))
      return target.toString()
    },
    exchange(form) {
      if (form.client_id !== clientId)
        return [401, { ok: false, error: "invalid_client" }]
      if (form.grant_type === "authorization_code") {
        const entry = codes.get(form.code)
        log.codes.push({ code: form.code, used: entry?.used ?? null })
        if (!entry || entry.used) return [400, { ok: false, error: "invalid_grant" }]
        entry.used = true
        if (entry.challenge) {
          const verifier = form.code_verifier ?? ""
          const computed =
            entry.method === "S256"
              ? createHash("sha256").update(verifier).digest("base64url")
              : verifier
          if (computed !== entry.challenge)
            return [400, { ok: false, error: "invalid_grant" }]
        } else if (form.client_secret !== clientSecret)
          return [401, { ok: false, error: "invalid_client" }]
        return [200, shaped(issue(entry.account))]
      }
      if (form.grant_type === "refresh_token") {
        const entry = refresh.get(form.refresh_token)
        if (!entry) return [400, { ok: false, error: "invalid_grant" }]
        if (entry.used) {
          log.reuses.push({
            account: entry.account,
            fingerprint: fingerprint(form.refresh_token),
          })
          return [400, { ok: false, error: "invalid_grant" }]
        }
        entry.used = true
        log.refreshes.push({
          account: entry.account,
          fingerprint: fingerprint(form.refresh_token),
          at: now(),
        })
        return [200, shaped(issue(entry.account))]
      }
      return [400, { ok: false, error: "unsupported_grant_type" }]
    },
    check(header) {
      const bearer = /^Bearer\s+(.+)$/i.exec(header ?? "")?.[1]
      const entry = bearer ? access.get(bearer) : null
      if (!entry)
        return { account: null, error: "invalid_auth", fingerprint: fingerprint(bearer) }
      if (entry.expiresAt <= now())
        return {
          account: entry.account,
          error: "token_expired",
          fingerprint: fingerprint(bearer),
        }
      return { account: entry.account, error: null, fingerprint: fingerprint(bearer) }
    },
    expire(account) {
      for (const entry of access.values())
        if (account === undefined || entry.account === account) entry.expiresAt = 0
    },
    issue,
    log,
  }
}

export async function startFakeOAuthRotating(options = {}) {
  const oauth = oauthRotating(options)
  const server = createServer(async (request, response) => {
    const url = new URL(request.url ?? "/", "http://fake")
    const send = (status, body) => {
      response.writeHead(status, { "content-type": "application/json" })
      response.end(JSON.stringify(body))
    }
    if (request.method === "GET" && url.pathname === "/oauth/authorize") {
      const location = oauth.authorize(url)
      if (!location) return send(400, { ok: false, error: "invalid_request" })
      response.writeHead(302, { location })
      response.end()
      return
    }
    if (request.method === "POST" && url.pathname === "/oauth/token") {
      const form = await bodyOf(request).catch(() => null)
      if (!form) return send(400, { ok: false, error: "invalid_request" })
      const [status, body] = oauth.exchange(form)
      send(status, body)
      return
    }
    send(404, { ok: false, error: "not_found" })
  })
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
  const url = `http://127.0.0.1:${server.address().port}`
  return {
    ...oauth,
    url,
    authorizeUrl: `${url}/oauth/authorize`,
    tokenUrl: `${url}/oauth/token`,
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

export { bodyOf }
