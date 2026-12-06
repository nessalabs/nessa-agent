/**
 * A hosted organization's identity provider, on this machine, for the
 * stress check's hosted sign-in steps (`hostedSignIn`, `revocationDelay`
 * and the two-replica `hostedFailover`). It answers as WorkOS does
 * (AuthKit for sign-in, the Events API for the directory), so a gateway
 * started with `NESSA_IDENTITY_PROVIDER=workos` reads it exactly as it reads
 * the real one (`crates/nessa-auth/src/adapters/workos/`).
 * Started with `provider: "oidc"` it is a plain OIDC provider instead: the
 * gateway is told it has no directory feed, and sign-in needs no organization.
 *
 * ```text
 *   GET  /.well-known/openid-configuration  discovery; issuer is this origin
 *   GET  /oauth2/jwks                       one ES256 key
 *   GET  /oauth2/authorize                  approves at once as `login_hint`
 *                                           (else `signInAs`): 302 to
 *                                           redirect_uri with code and state
 *   POST /oauth2/token                      authorization_code (PKCE S256,
 *                                           once per code) or refresh_token
 *                                           (each refresh token works once)
 *   GET  /events                            membership events after a cursor
 *                                           or from range_start (bearer key)
 *   GET  /user_management/organization_memberships
 *                                           active members, paged (bearer key)
 *   GET  /user_management/users             the active members' user records,
 *                                           paged (bearer key)
 *   GET  /user_management/users/{id}        one user record (bearer key)
 * ```
 *
 * The directory starts empty. `member(user, role)` adds or changes a
 * membership and `remove(user)` deletes it, each one event, as the
 * provider's admin console would. `token(user)` mints the token a client
 * presents, as the code exchange would, for clients that sign in without a
 * browser.
 *
 * Token shapes follow WorkOS's documented ones: the ID token carries identity
 * only, and the organization (`org_id`) is in the access token, whose `aud`
 * is the environment's client id and whose `client_id` is the application's. `role` stands for a JWT-template claim. In plain OIDC
 * mode the ID token carries the organization and role.
 */
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto"
import { createServer } from "node:http"

export const FAKE_OIDC_CLIENT = "client_stress"
export const FAKE_OIDC_ENVIRONMENT = "client_environment_stress"
export const FAKE_OIDC_ORGANIZATION = "org_stress"
export const FAKE_OIDC_API_KEY = "sk_test_stress"
export const FAKE_OIDC_ADMIN_ROLE = "admin"
const KID = "stress-key-1"

const base64url = (bytes) => Buffer.from(bytes).toString("base64url")

/**
 * Start the provider. `ttl` is the ID tokens' lifetime in seconds; the
 * revocation steps shorten it so the token path is measured in seconds.
 */
export async function startFakeOidc({
  ttl = 300,
  pageSize = 100,
  provider = "workos",
  organization = true,
  groupsClaim = "groups",
  refreshTokens = true,
} = {}) {
  const { privateKey, publicKey } = generateKeyPairSync("ec", { namedCurve: "P-256" })
  const jwk = {
    ...publicKey.export({ format: "jwk" }),
    kid: KID,
    alg: "ES256",
    use: "sig",
  }
  /** Membership events, oldest first: `{id, event, data, created_at}`. */
  const events = []
  /** `user -> membership`, as the provider holds it now. */
  const memberships = new Map()
  const codes = new Map()
  const refreshable = new Map()
  const profiles = new Map()
  const asked = { events: 0, memberships: 0, users: 0, token: 0, refused: 0 }
  let issuesRefreshTokens = refreshTokens
  let signInAs = null
  let lifetime = ttl
  let throttled = 0
  let sequence = 0
  let base = ""

  const jwt = (typ, claims) => {
    const header = base64url(JSON.stringify({ alg: "ES256", typ, kid: KID }))
    const body = base64url(JSON.stringify(claims))
    const signed = sign("sha256", Buffer.from(`${header}.${body}`), {
      key: privateKey,
      dsaEncoding: "ieee-p1363",
    })
    return `${header}.${body}.${base64url(signed)}`
  }

  const times = () => {
    const now = Math.floor(Date.now() / 1000)
    return { iat: now, exp: now + lifetime }
  }

  const organizationClaims = (user) =>
    organization
      ? {
          org_id: FAKE_OIDC_ORGANIZATION,
          role: memberships.get(user)?.role?.slug ?? "member",
        }
      : {}

  const profileClaims = (user) => {
    const {
      email = `${user}@stress.example`,
      emailVerified = true,
      name,
      groups,
    } = profiles.get(user) ?? {}
    return {
      email,
      ...(emailVerified === "absent" ? {} : { email_verified: emailVerified }),
      ...(name === undefined ? {} : { name }),
      ...(groups === undefined ? {} : { [groupsClaim]: groups }),
    }
  }

  const userRecord = (user) => {
    const {
      email = `${user}@stress.example`,
      emailVerified = true,
      name,
    } = profiles.get(user) ?? {}
    const [first, ...rest] = (name ?? "").split(" ")
    return {
      object: "user",
      id: user,
      email,
      email_verified: emailVerified === true,
      first_name: first || null,
      last_name: rest.join(" ") || null,
    }
  }

  const idToken = (user) =>
    jwt("JWT", {
      iss: base,
      sub: user,
      aud: FAKE_OIDC_CLIENT,
      ...profileClaims(user),
      ...(provider === "workos"
        ? {}
        : { azp: FAKE_OIDC_CLIENT, ...organizationClaims(user) }),
      ...times(),
    })

  const accessToken = (user) =>
    jwt("at+jwt", {
      iss: base,
      sub: user,
      aud: FAKE_OIDC_ENVIRONMENT,
      client_id: FAKE_OIDC_CLIENT,
      sid: `consent_${user}`,
      jti: base64url(randomBytes(9)),
      ...organizationClaims(user),
      ...times(),
    })

  const presented = (user) => (provider === "workos" ? accessToken(user) : idToken(user))

  const tokens = (user) => {
    const issued = {
      token_type: "Bearer",
      id_token: idToken(user),
      access_token: accessToken(user),
      expires_in: lifetime,
    }
    if (!issuesRefreshTokens) return issued
    const refresh = base64url(randomBytes(24))
    refreshable.set(refresh, user)
    return { ...issued, refresh_token: refresh }
  }

  const record = (kind, membership) => {
    sequence += 1
    events.push({
      object: "event",
      id: `evt_${String(sequence).padStart(8, "0")}`,
      event: kind,
      data: membership,
      created_at: new Date().toISOString(),
    })
  }

  const json = (response, status, body) => {
    response.writeHead(status, {
      "content-type": "application/json",
      "access-control-allow-origin": "*",
    })
    response.end(JSON.stringify(body))
  }

  const body = (request) =>
    new Promise((done) => {
      const parts = []
      request.on("data", (part) => parts.push(part))
      request.on("end", () => done(Buffer.concat(parts).toString("utf8")))
    })

  const server = createServer(async (request, response) => {
    const url = new URL(request.url, base)
    const keyed = request.headers.authorization === `Bearer ${FAKE_OIDC_API_KEY}`
    try {
      if (url.pathname === "/.well-known/openid-configuration")
        return json(response, 200, {
          issuer: base,
          authorization_endpoint: `${base}/oauth2/authorize`,
          token_endpoint: `${base}/oauth2/token`,
          jwks_uri: `${base}/oauth2/jwks`,
          response_types_supported: ["code"],
          code_challenge_methods_supported: ["S256"],
          id_token_signing_alg_values_supported: ["ES256"],
        })
      if (url.pathname === "/oauth2/jwks") return json(response, 200, { keys: [jwk] })
      if (url.pathname === "/oauth2/authorize") {
        const query = url.searchParams
        if (
          query.get("client_id") !== FAKE_OIDC_CLIENT ||
          query.get("code_challenge_method") !== "S256" ||
          (provider === "workos" &&
            query.get("organization_id") !== FAKE_OIDC_ORGANIZATION) ||
          !(query.get("login_hint") ?? signInAs)
        )
          return json(response, 400, { error: "invalid_request" })
        const code = base64url(randomBytes(18))
        codes.set(code, {
          user: query.get("login_hint") ?? signInAs,
          challenge: query.get("code_challenge"),
          redirect: query.get("redirect_uri"),
        })
        const back = new URL(query.get("redirect_uri"))
        back.searchParams.set("code", code)
        back.searchParams.set("state", query.get("state") ?? "")
        response.writeHead(302, { location: back.href })
        return response.end()
      }
      if (url.pathname === "/oauth2/token" && request.method === "POST") {
        asked.token += 1
        const form = new URLSearchParams(await body(request))
        if (form.get("grant_type") === "authorization_code") {
          const held = codes.get(form.get("code"))
          codes.delete(form.get("code"))
          const verifier = form.get("code_verifier") ?? ""
          const challenge = base64url(createHash("sha256").update(verifier).digest())
          if (
            !held ||
            held.challenge !== challenge ||
            held.redirect !== form.get("redirect_uri")
          )
            return json(response, 400, { error: "invalid_grant" })
          return json(response, 200, tokens(held.user))
        }
        if (form.get("grant_type") === "refresh_token" && throttled > 0) {
          throttled -= 1
          return json(response, 429, { error: "rate_limited" })
        }
        if (form.get("grant_type") === "refresh_token") {
          const user = refreshable.get(form.get("refresh_token"))
          refreshable.delete(form.get("refresh_token"))
          if (!user || (organization && memberships.get(user)?.status !== "active"))
            return json(response, 400, { error: "invalid_grant" })
          return json(response, 200, tokens(user))
        }
        return json(response, 400, { error: "unsupported_grant_type" })
      }
      if (url.pathname === "/events") {
        if (!keyed) return json(response, 401, { message: "Unauthorized" })
        asked.events += 1
        const query = url.searchParams
        if (query.get("organization_id") !== FAKE_OIDC_ORGANIZATION)
          return json(response, 422, { code: "invalid_organization" })
        let from = 0
        if (query.has("after")) {
          const at = events.findIndex((each) => each.id === query.get("after"))
          if (at < 0) {
            asked.refused += 1
            return json(response, 400, { code: "invalid_cursor" })
          }
          from = at + 1
        } else if (query.has("range_start")) {
          const start = Date.parse(query.get("range_start"))
          from = events.findIndex((each) => Date.parse(each.created_at) >= start)
          if (from < 0) from = events.length
        }
        const limit = Math.min(Number(query.get("limit") ?? 10), pageSize)
        const data = events.slice(from, from + limit)
        return json(response, 200, {
          object: "list",
          data,
          list_metadata: { after: data.at(-1)?.id ?? null },
        })
      }
      if (url.pathname === "/user_management/organization_memberships") {
        if (!keyed) return json(response, 401, { message: "Unauthorized" })
        asked.memberships += 1
        const active = [...memberships.values()].filter(
          (each) => each.status === "active",
        )
        const after = url.searchParams.get("after")
        const from = after ? active.findIndex((each) => each.id === after) + 1 : 0
        const data = active.slice(from, from + pageSize)
        const more = from + pageSize < active.length
        return json(response, 200, {
          object: "list",
          data,
          list_metadata: { after: more ? data.at(-1).id : null },
        })
      }
      if (url.pathname === "/user_management/users") {
        if (!keyed) return json(response, 401, { message: "Unauthorized" })
        asked.users += 1
        if (url.searchParams.get("organization_id") !== FAKE_OIDC_ORGANIZATION)
          return json(response, 422, { code: "invalid_organization" })
        const active = [...memberships.values()]
          .filter((each) => each.status === "active")
          .map((each) => userRecord(each.user_id))
        const after = url.searchParams.get("after")
        const from = after ? active.findIndex((each) => each.id === after) + 1 : 0
        const data = active.slice(from, from + pageSize)
        const more = from + pageSize < active.length
        return json(response, 200, {
          object: "list",
          data,
          list_metadata: { after: more ? data.at(-1).id : null },
        })
      }
      if (url.pathname.startsWith("/user_management/users/")) {
        if (!keyed) return json(response, 401, { message: "Unauthorized" })
        asked.users += 1
        const user = decodeURIComponent(
          url.pathname.slice("/user_management/users/".length),
        )
        if (!memberships.has(user) && !profiles.has(user))
          return json(response, 404, { code: "entity_not_found" })
        return json(response, 200, userRecord(user))
      }
      json(response, 404, { error: "not_found" })
    } catch (error) {
      json(response, 500, { error: String(error) })
    }
  })
  await new Promise((done) => server.listen(0, "127.0.0.1", done))
  base = `http://127.0.0.1:${server.address().port}`

  return {
    issuer: base,
    asked,
    /** The gateway's environment for a hosted organization served by this provider. */
    environment: () => ({
      NESSA_IDENTITY_PROVIDER: provider,
      NESSA_IDENTITY_ISSUER: base,
      NESSA_IDENTITY_CLIENT_ID: FAKE_OIDC_CLIENT,
      ...(organization ? { NESSA_IDENTITY_ORGANIZATION: FAKE_OIDC_ORGANIZATION } : {}),
      NESSA_IDENTITY_ADMIN_ROLE: FAKE_OIDC_ADMIN_ROLE,
      ...(provider === "workos"
        ? {
            NESSA_IDENTITY_API_URL: base,
            NESSA_IDENTITY_API_KEY: FAKE_OIDC_API_KEY,
            NESSA_IDENTITY_TOKEN_AUDIENCE: FAKE_OIDC_ENVIRONMENT,
          }
        : {}),
    }),
    /** Add `user` to the organization, or change their role: one event. */
    member(user, role = "member") {
      const known = memberships.get(user)
      const membership = {
        object: "organization_membership",
        id: known?.id ?? `om_${user}`,
        user_id: user,
        organization_id: FAKE_OIDC_ORGANIZATION,
        role: { slug: role },
        status: "active",
      }
      memberships.set(user, membership)
      record(
        known ? "organization_membership.updated" : "organization_membership.created",
        membership,
      )
    },
    /** Take `user` out of the organization: one deleted event. */
    remove(user) {
      const known = memberships.get(user)
      if (!known) return
      memberships.delete(user)
      record("organization_membership.deleted", known)
    },
    /** Forget every event, as 90 days passing would: cursors stop working. */
    expireEvents() {
      events.splice(0, events.length)
    },
    person(user, profile) {
      profiles.set(user, profile)
    },
    issueRefreshTokens(issue) {
      issuesRefreshTokens = issue
    },
    /** The person the next browser approval signs in. */
    signInAs(user) {
      signInAs = user
    },
    /** Answer the next `count` refreshes 429, spending no refresh token. */
    throttle(count) {
      throttled = count
    },
    /** Change the lifetime of tokens minted from now on. */
    lifetime(seconds) {
      lifetime = seconds
    },
    /** Tokens for `user`, as the code exchange returns them. */
    tokens,
    /** The token a client presents for `user`, as the code exchange would return it. */
    token: presented,
    close: () =>
      new Promise((done) => {
        server.closeAllConnections?.()
        server.close(() => done())
      }),
  }
}
