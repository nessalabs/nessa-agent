import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto"
import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import { realTimer, type Timer } from "./time.ts"

export const HOSTED_OIDC_CLIENT = "client_eval_hosted"
export const HOSTED_OIDC_ENVIRONMENT = "client_environment_eval_hosted"
export const HOSTED_OIDC_ORGANIZATION = "org_eval_hosted"
export const HOSTED_OIDC_API_KEY = "sk_test_eval_hosted"
export const HOSTED_OIDC_ADMIN_ROLE = "admin"

const KID = "eval-hosted-key-1"

export type HostedProviderKind = "workos" | "oidc"

export type HostedProfile = {
  readonly email?: string
  readonly emailVerified?: boolean | "absent"
  readonly name?: string
  readonly groups?: readonly string[]
}

export type HostedMembership = {
  readonly object: "organization_membership"
  readonly id: string
  readonly user_id: string
  readonly organization_id: string
  readonly role: { readonly slug: string }
  readonly status: "active"
}

export type HostedEvent = {
  readonly object: "event"
  readonly id: string
  readonly event: string
  readonly data: HostedMembership
  readonly created_at: string
}

export type HostedAsked = {
  events: number
  memberships: number
  users: number
  token: number
  refused: number
}

export type HostedTokens = {
  readonly token_type: "Bearer"
  readonly id_token: string
  readonly access_token: string
  readonly expires_in: number
  readonly refresh_token?: string
}

export type HostedOidcOptions = {
  readonly ttl?: number
  readonly pageSize?: number
  readonly provider?: HostedProviderKind
  readonly organization?: boolean
  readonly groupsClaim?: string
  readonly timer?: Timer
}

export type HostedIdentityProvider = {
  readonly issuer: string
  readonly provider: HostedProviderKind
  readonly asked: Readonly<HostedAsked>
  environment(): Record<string, string>
  member(user: string, role?: string): void
  remove(user: string): void
  expireEvents(): void
  token(user: string): string
  idToken(user: string, nonce?: string): string
  signInAs(user: string): void
  issueRefreshTokens(issue: boolean): void
  activeMembers(): readonly HostedMembership[]
  person(user: string, profile: HostedProfile): void
  throttle(count: number): void
  close(): Promise<void>
}

const base64url = (bytes: Uint8Array | string) => Buffer.from(bytes).toString("base64url")

function readBody(request: IncomingMessage): Promise<string> {
  return new Promise((resolve, reject) => {
    const parts: Buffer[] = []
    request.on("data", (part: Buffer) => parts.push(part))
    request.on("end", () => resolve(Buffer.concat(parts).toString("utf8")))
    request.on("error", reject)
  })
}

export async function startHostedOidc(
  options: HostedOidcOptions = {},
): Promise<HostedIdentityProvider> {
  const provider = options.provider ?? "workos"
  const organization = options.organization ?? true
  const groupsClaim = options.groupsClaim ?? "groups"
  const pageSize = options.pageSize ?? 100
  const tokenLifetime = options.ttl ?? 300
  const timer = options.timer ?? realTimer()

  const { privateKey, publicKey } = generateKeyPairSync("ec", { namedCurve: "P-256" })
  const jwk = {
    ...publicKey.export({ format: "jwk" }),
    kid: KID,
    alg: "ES256",
    use: "sig",
  }

  const events: HostedEvent[] = []
  const memberships = new Map<string, HostedMembership>()
  const codes = new Map<
    string,
    {
      readonly user: string
      readonly challenge: string
      readonly redirect: string
      readonly nonce?: string
    }
  >()
  const refreshable = new Map<string, string>()
  const profiles = new Map<string, HostedProfile>()
  const asked: HostedAsked = { events: 0, memberships: 0, users: 0, token: 0, refused: 0 }

  let throttled = 0
  let issueRefresh = true
  let defaultUser: string | undefined
  let sequence = 0
  let base = ""

  const signJwt = (typ: string, claims: Record<string, unknown>) => {
    const header = base64url(JSON.stringify({ alg: "ES256", typ, kid: KID }))
    const body = base64url(JSON.stringify(claims))
    const signed = sign("sha256", Buffer.from(`${header}.${body}`), {
      key: privateKey,
      dsaEncoding: "ieee-p1363",
    })
    return `${header}.${body}.${base64url(signed)}`
  }

  const wallNow = () => (timer.wallNow ? timer.wallNow() : timer.now())

  const times = () => {
    const now = Math.floor(wallNow() / 1000)
    return { iat: now, exp: now + tokenLifetime }
  }

  const organizationClaims = (user: string): Record<string, unknown> =>
    organization
      ? {
          org_id: HOSTED_OIDC_ORGANIZATION,
          role: memberships.get(user)?.role.slug ?? "member",
        }
      : {}

  const profileClaims = (user: string): Record<string, unknown> => {
    const profile = profiles.get(user) ?? {}
    const email = profile.email ?? `${user}@eval.example`
    const emailVerified = profile.emailVerified ?? true
    return {
      email,
      ...(emailVerified === "absent" ? {} : { email_verified: emailVerified }),
      ...(profile.name === undefined ? {} : { name: profile.name }),
      ...(profile.groups === undefined ? {} : { [groupsClaim]: profile.groups }),
    }
  }

  const userRecord = (user: string) => {
    const profile = profiles.get(user) ?? {}
    const email = profile.email ?? `${user}@eval.example`
    const emailVerified = profile.emailVerified ?? true
    const [first, ...rest] = (profile.name ?? "").split(" ")
    return {
      object: "user",
      id: user,
      email,
      email_verified: emailVerified === true,
      first_name: first || null,
      last_name: rest.join(" ") || null,
    }
  }

  const idToken = (user: string, nonce?: string) =>
    signJwt("JWT", {
      iss: base,
      sub: user,
      aud: HOSTED_OIDC_CLIENT,
      ...profileClaims(user),
      ...(provider === "workos"
        ? {}
        : { azp: HOSTED_OIDC_CLIENT, ...organizationClaims(user) }),
      ...(nonce === undefined ? {} : { nonce }),
      ...times(),
    })

  const accessToken = (user: string) =>
    signJwt("at+jwt", {
      iss: base,
      sub: user,
      aud: HOSTED_OIDC_ENVIRONMENT,
      client_id: HOSTED_OIDC_CLIENT,
      sid: `consent_${user}`,
      jti: base64url(randomBytes(9)),
      ...organizationClaims(user),
      ...times(),
    })

  const mintTokens = (user: string, nonce?: string): HostedTokens => {
    const tokens: HostedTokens = {
      token_type: "Bearer",
      id_token: idToken(user, nonce),
      access_token: accessToken(user),
      expires_in: tokenLifetime,
      ...(issueRefresh
        ? (() => {
            const refresh = base64url(randomBytes(24))
            refreshable.set(refresh, user)
            return { refresh_token: refresh }
          })()
        : {}),
    }
    return tokens
  }

  const recordEvent = (kind: string, membership: HostedMembership) => {
    sequence += 1
    events.push({
      object: "event",
      id: `evt_${String(sequence).padStart(8, "0")}`,
      event: kind,
      data: membership,
      created_at: new Date(wallNow()).toISOString(),
    })
  }

  const sendJson = (response: ServerResponse, status: number, payload: unknown) => {
    response.writeHead(status, {
      "content-type": "application/json",
      "access-control-allow-origin": "*",
    })
    response.end(JSON.stringify(payload))
  }

  const server = createServer((request, response) => {
    void (async () => {
      const url = new URL(request.url ?? "/", base)
      const keyed = request.headers.authorization === `Bearer ${HOSTED_OIDC_API_KEY}`
      try {
        if (url.pathname === "/.well-known/openid-configuration") {
          sendJson(response, 200, {
            issuer: base,
            authorization_endpoint: `${base}/oauth2/authorize`,
            token_endpoint: `${base}/oauth2/token`,
            jwks_uri: `${base}/oauth2/jwks`,
            response_types_supported: ["code"],
            code_challenge_methods_supported: ["S256"],
            id_token_signing_alg_values_supported: ["ES256"],
          })
          return
        }
        if (url.pathname === "/oauth2/jwks") {
          sendJson(response, 200, { keys: [jwk] })
          return
        }
        if (url.pathname === "/oauth2/authorize") {
          const query = url.searchParams
          const chosenUser = query.get("login_hint") ?? defaultUser
          const redirectUri = query.get("redirect_uri")
          const challenge = query.get("code_challenge")
          if (
            query.get("client_id") !== HOSTED_OIDC_CLIENT ||
            query.get("code_challenge_method") !== "S256" ||
            (provider === "workos" &&
              query.get("organization_id") !== HOSTED_OIDC_ORGANIZATION) ||
            !chosenUser ||
            !redirectUri ||
            !challenge
          ) {
            sendJson(response, 400, { error: "invalid_request" })
            return
          }
          const code = base64url(randomBytes(18))
          const nonce = query.get("nonce") ?? undefined
          codes.set(code, { user: chosenUser, challenge, redirect: redirectUri, nonce })
          const back = new URL(redirectUri)
          back.searchParams.set("code", code)
          back.searchParams.set("state", query.get("state") ?? "")
          response.writeHead(302, { location: back.href })
          response.end()
          return
        }
        if (url.pathname === "/oauth2/token" && request.method === "POST") {
          asked.token += 1
          const form = new URLSearchParams(await readBody(request))
          const grantType = form.get("grant_type")
          if (grantType === "authorization_code") {
            const code = form.get("code") ?? ""
            const held = codes.get(code)
            codes.delete(code)
            const verifier = form.get("code_verifier") ?? ""
            const challenge = base64url(createHash("sha256").update(verifier).digest())
            if (
              !held ||
              held.challenge !== challenge ||
              held.redirect !== form.get("redirect_uri")
            ) {
              sendJson(response, 400, { error: "invalid_grant" })
              return
            }
            sendJson(response, 200, mintTokens(held.user, held.nonce))
            return
          }
          if (grantType === "refresh_token" && throttled > 0) {
            throttled -= 1
            sendJson(response, 429, { error: "rate_limited" })
            return
          }
          if (grantType === "refresh_token") {
            const refresh = form.get("refresh_token") ?? ""
            const user = refreshable.get(refresh)
            refreshable.delete(refresh)
            if (!user || (organization && memberships.get(user)?.status !== "active")) {
              sendJson(response, 400, { error: "invalid_grant" })
              return
            }
            sendJson(response, 200, mintTokens(user))
            return
          }
          sendJson(response, 400, { error: "unsupported_grant_type" })
          return
        }
        if (url.pathname === "/events") {
          if (!keyed) {
            sendJson(response, 401, { message: "Unauthorized" })
            return
          }
          asked.events += 1
          const query = url.searchParams
          if (query.get("organization_id") !== HOSTED_OIDC_ORGANIZATION) {
            sendJson(response, 422, { code: "invalid_organization" })
            return
          }
          let from = 0
          const after = query.get("after")
          const rangeStart = query.get("range_start")
          if (after !== null) {
            const at = events.findIndex((each) => each.id === after)
            if (at < 0) {
              asked.refused += 1
              sendJson(response, 400, { code: "invalid_cursor" })
              return
            }
            from = at + 1
          } else if (rangeStart !== null) {
            const start = Date.parse(rangeStart)
            from = events.findIndex((each) => Date.parse(each.created_at) >= start)
            if (from < 0) from = events.length
          }
          const limit = Math.min(Number(query.get("limit") ?? 10), pageSize)
          const data = events.slice(from, from + limit)
          sendJson(response, 200, {
            object: "list",
            data,
            list_metadata: { after: data.at(-1)?.id ?? null },
          })
          return
        }
        if (url.pathname === "/user_management/organization_memberships") {
          if (!keyed) {
            sendJson(response, 401, { message: "Unauthorized" })
            return
          }
          asked.memberships += 1
          const active = [...memberships.values()].filter(
            (each) => each.status === "active",
          )
          const after = url.searchParams.get("after")
          const from = after ? active.findIndex((each) => each.id === after) + 1 : 0
          const data = active.slice(from, from + pageSize)
          const more = from + pageSize < active.length
          sendJson(response, 200, {
            object: "list",
            data,
            list_metadata: { after: more ? (data.at(-1)?.id ?? null) : null },
          })
          return
        }
        if (url.pathname === "/user_management/users") {
          if (!keyed) {
            sendJson(response, 401, { message: "Unauthorized" })
            return
          }
          asked.users += 1
          if (url.searchParams.get("organization_id") !== HOSTED_OIDC_ORGANIZATION) {
            sendJson(response, 422, { code: "invalid_organization" })
            return
          }
          const active = [...memberships.values()]
            .filter((each) => each.status === "active")
            .map((each) => userRecord(each.user_id))
          const after = url.searchParams.get("after")
          const from = after ? active.findIndex((each) => each.id === after) + 1 : 0
          const data = active.slice(from, from + pageSize)
          const more = from + pageSize < active.length
          sendJson(response, 200, {
            object: "list",
            data,
            list_metadata: { after: more ? (data.at(-1)?.id ?? null) : null },
          })
          return
        }
        if (url.pathname.startsWith("/user_management/users/")) {
          if (!keyed) {
            sendJson(response, 401, { message: "Unauthorized" })
            return
          }
          asked.users += 1
          const user = decodeURIComponent(
            url.pathname.slice("/user_management/users/".length),
          )
          if (!memberships.has(user) && !profiles.has(user)) {
            sendJson(response, 404, { code: "entity_not_found" })
            return
          }
          sendJson(response, 200, userRecord(user))
          return
        }
        sendJson(response, 404, { error: "not_found" })
      } catch (error) {
        if (!response.headersSent) sendJson(response, 500, { error: String(error) })
      }
    })()
  })

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => resolve())
  })
  const address = server.address()
  if (typeof address !== "object" || address === null) {
    server.close()
    throw new Error("the hosted identity provider got no port")
  }
  base = `http://127.0.0.1:${address.port}`

  return {
    issuer: base,
    provider,
    asked,
    environment: () => ({
      NESSA_IDENTITY_PROVIDER: provider,
      NESSA_IDENTITY_ISSUER: base,
      NESSA_IDENTITY_CLIENT_ID: HOSTED_OIDC_CLIENT,
      ...(organization ? { NESSA_IDENTITY_ORGANIZATION: HOSTED_OIDC_ORGANIZATION } : {}),
      NESSA_IDENTITY_ADMIN_ROLE: HOSTED_OIDC_ADMIN_ROLE,
      ...(provider === "workos"
        ? {
            NESSA_IDENTITY_API_URL: base,
            NESSA_IDENTITY_API_KEY: HOSTED_OIDC_API_KEY,
            NESSA_IDENTITY_TOKEN_AUDIENCE: HOSTED_OIDC_ENVIRONMENT,
          }
        : {}),
    }),
    member(user, role = "member") {
      const known = memberships.get(user)
      const membership: HostedMembership = {
        object: "organization_membership",
        id: known?.id ?? `om_${user}`,
        user_id: user,
        organization_id: HOSTED_OIDC_ORGANIZATION,
        role: { slug: role },
        status: "active",
      }
      memberships.set(user, membership)
      recordEvent(
        known ? "organization_membership.updated" : "organization_membership.created",
        membership,
      )
    },
    remove(user) {
      const known = memberships.get(user)
      if (!known) return
      memberships.delete(user)
      recordEvent("organization_membership.deleted", known)
    },
    expireEvents() {
      events.length = 0
    },
    token: (user) => accessToken(user),
    idToken: (user, nonce) => idToken(user, nonce),
    signInAs(user) {
      defaultUser = user
    },
    issueRefreshTokens(issue) {
      issueRefresh = issue
    },
    activeMembers: () => [...memberships.values()],
    person(user, profile) {
      profiles.set(user, profile)
    },
    throttle(count) {
      throttled = count
    },
    close: () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections()
        server.close(() => resolve())
      }),
  }
}
