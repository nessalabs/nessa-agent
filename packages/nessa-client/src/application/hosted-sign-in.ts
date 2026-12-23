/**
 * Sign in to a hosted organization gateway with its identity provider
 * (`docs/state/services/auth/auth-hosted-sign-in.md`).
 *
 * ```text
 *   GET <gateway>/.well-known/nessa-identity   which provider, client id, audience
 *   GET <issuer>/.well-known/openid-configuration
 *   browser → authorization endpoint (PKCE S256, state) → redirect with code
 *   POST token endpoint (code + verifier)       the presented token + refresh token
 *   session.authenticate(token)                 on this gateway only
 *   before expiry: POST token endpoint (refresh) → session.refresh(new token)
 * ```
 *
 * Plain OpenID Connect: nothing here names a vendor. The tokens are held for
 * one gateway, keyed by its origin and audience, and are only ever handed to
 * a connection to that origin: a credential source asked for another host
 * refuses. The presented token is the one the gateway's discovery names: the
 * ID token for plain OIDC, the access token for a provider that names the
 * organization only there.
 *
 * A gateway's tokens have one holder at a time in this realm
 * (`docs/state/services/auth/auth-hosted-token-holder.md`): a refresh holds
 * them from its read through the provider's answer to its write, and a
 * sign-in or sign-out waits for it rather than being undone by it.
 */
import hostedReturnDefaults from "../../../../protocol/defaults/hosted-sign-in-return.json" with { type: "json" }
import { parseUniqueJson } from "../domain/unique-json.js"
import type { IdentityProviderDiscovery } from "../generated/product.js"
import {
  NessaCredentialUnavailableError,
  type CredentialSource,
} from "../ports/credential-source.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { refusalCode } from "./refusal-code.js"

/** The tokens one gateway's sign-in holds. `expiresAt` is the presented token's `exp`, in seconds. */
export type HostedTokens = {
  token: string
  refreshToken?: string
  expiresAt: number
  /** The presented token's `iat`, when it has one: short-lived tokens refresh sooner. */
  issuedAt?: number
}

/** Where a host keeps a gateway's tokens (a keychain, a private file). Keys name the gateway, never the person. */
export interface HostedTokenStore {
  load(key: string): Promise<HostedTokens | undefined>
  save(key: string, tokens: HostedTokens | undefined): Promise<void>
  /**
   * Where the tokens are kept. Stores that name the same place read and
   * write the same tokens, so they share each gateway's turn and
   * generation. A store that names none keeps them in the realm's one
   * place: every such store in this window is the same tokens (a desktop
   * reconnect makes a new store over the same gateway entry).
   */
  readonly place?: object
}

/** One gateway's tokens in one place: whose turn it is, and their generation. */
interface Slot {
  holder: Promise<unknown> | undefined
  generation: number
}

const REALM = {}
const places = new WeakMap<object, Map<string, Slot>>()

/** The one slot for gateway `key` in the place `store` keeps its tokens. */
function slotOf(store: HostedTokenStore, key: string): Slot {
  const place = store.place ?? REALM
  let slots = places.get(place)
  if (!slots) places.set(place, (slots = new Map()))
  let slot = slots.get(key)
  if (!slot) slots.set(key, (slot = { holder: undefined, generation: 0 }))
  return slot
}

/**
 * Run `work` once every earlier holder of `slot` has finished, whichever
 * `HostedSignIn` it came through: a reconnect makes a new one, and it must
 * still wait for a refresh the last one has out.
 */
function holding<T>(slot: Slot, work: () => Promise<T>): Promise<T> {
  const before = slot.holder ?? Promise.resolve()
  const turn = before.then(work, work)
  const settled = turn.then(
    () => {},
    () => {},
  )
  slot.holder = settled
  void settled.then(() => {
    if (slot.holder === settled) slot.holder = undefined
  })
  return turn
}

/** Keeps tokens for this process only, in a place of its own. */
export class MemoryHostedTokenStore implements HostedTokenStore {
  readonly place = this
  private readonly held = new Map<string, HostedTokens>()
  async load(key: string) {
    return this.held.get(key)
  }
  async save(key: string, tokens: HostedTokens | undefined) {
    if (tokens) this.held.set(key, tokens)
    else this.held.delete(key)
  }
}

export const HOSTED_REDIRECT_REFUSED_MESSAGE =
  "This organization's sign-in doesn't accept this app's return address."

export type HostedRedirectProbeAnswer = {
  readonly status: number
  readonly location?: string | null
  readonly contentType?: string | null
  readonly body?: string | null
}

export type HostedRedirectProbe = (
  authorizeUrl: string,
) => Promise<HostedRedirectProbeAnswer | null | undefined>

const REDIRECT_DIRECT_ERRORS = new Set(hostedReturnDefaults.redirectRefusal.directErrors)
const REDIRECT_COMPATIBLE_ERRORS = new Set(
  hostedReturnDefaults.redirectRefusal.compatibleErrors,
)
const REDIRECT_NOUNS = hostedReturnDefaults.redirectRefusal.nouns
const REFUSAL_PHRASES = hostedReturnDefaults.redirectRefusal.phrases
const HTML_BLOCK_TAGS = new Set(hostedReturnDefaults.redirectRefusal.htmlBlockTags)

function matchesRedirectRefusalText(text: string): boolean {
  const detail = text.toLowerCase()
  return (
    REDIRECT_NOUNS.some((needle) => detail.includes(needle)) &&
    REFUSAL_PHRASES.some((needle) => detail.includes(needle))
  )
}

function isRedirectRefusal(error: unknown, description: unknown): boolean {
  const code = typeof error === "string" ? error.trim().toLowerCase() : ""
  if (REDIRECT_DIRECT_ERRORS.has(code)) return true
  if (code !== "" && !REDIRECT_COMPATIBLE_ERRORS.has(code)) return false
  return typeof description === "string" && matchesRedirectRefusalText(description)
}

function stripRequestUrls(segment: string): string {
  return segment.replace(/(?:https?:\/\/|\/)[^\s"'<>]*\?[^\s"'<>]*/gi, " ")
}

function htmlTagName(tag: string): string {
  const match = /^<\/?\s*([a-z0-9]+)/i.exec(tag)
  return match ? match[1].toLowerCase() : ""
}

function isHtmlOrTextRedirectRefusal(raw: string): boolean {
  const normalized = raw.replace(/<[^>]*>/g, (tag) =>
    HTML_BLOCK_TAGS.has(htmlTagName(tag)) ? "\n" : "",
  )
  for (const segment of normalized.split(/[\r\n]+/)) {
    const cleaned = stripRequestUrls(segment).trim()
    if (cleaned !== "" && matchesRedirectRefusalText(cleaned)) return true
  }
  return false
}

function authorizeProbeRefused(
  answer: HostedRedirectProbeAnswer,
  authorizeUrl: string,
): boolean {
  if (answer.status >= 300 && answer.status < 400) {
    if (!answer.location) return false
    let target: URL
    try {
      target = new URL(answer.location, authorizeUrl)
    } catch {
      return false
    }
    return isRedirectRefusal(
      target.searchParams.get("error"),
      target.searchParams.get("error_description"),
    )
  }
  if (answer.status === 400) {
    const raw = answer.body ?? ""
    const trimmed = raw.trimStart()
    const contentType = (answer.contentType ?? "").toLowerCase()
    const isJson =
      contentType.includes("json") || trimmed.startsWith("{") || trimmed.startsWith("[")
    if (isJson) {
      const parsed = parseUniqueJson(raw)
      if (typeof parsed !== "object" || parsed === null) return false
      const body = parsed as Record<string, unknown>
      return isRedirectRefusal(body.error, body.error_description)
    }
    return isHtmlOrTextRedirectRefusal(raw)
  }
  return false
}

const PROBE_BODY_LIMIT = 4096
const PROBE_TIMEOUT_MS = 5_000

async function readBoundedText(response: Response, limit: number): Promise<string> {
  const reader = response.body?.getReader()
  if (!reader) return (await response.text().catch(() => "")).slice(0, limit)
  const chunks: Uint8Array[] = []
  let total = 0
  try {
    while (total < limit) {
      const { done, value } = await reader.read()
      if (done || !value) break
      const take = Math.min(limit - total, value.byteLength)
      chunks.push(take === value.byteLength ? value : value.subarray(0, take))
      total += take
    }
  } finally {
    await reader.cancel().catch(() => {})
  }
  const combined = new Uint8Array(total)
  let offset = 0
  for (const chunk of chunks) {
    combined.set(chunk, offset)
    offset += chunk.byteLength
  }
  return new TextDecoder().decode(combined)
}

export class HostedSignInError extends Error {
  constructor(
    readonly code:
      | "not_hosted"
      | "provider_unreachable"
      | "provider_mismatch"
      | "redirect_refused"
      | "state_mismatch"
      | "refused"
      | "signed_out"
      | "superseded",
    message: string,
  ) {
    super(message)
    this.name = "HostedSignInError"
  }
}

type Fetch = (input: string, init?: RequestInit) => Promise<Response>

type ProviderMetadata = {
  authorizationEndpoint: string
  tokenEndpoint: string
}

/** Refresh this long before the presented token expires, or a quarter of its life if that is shorter. */
export const HOSTED_REFRESH_LEAD_SECONDS = 60

function refreshLead(tokens: HostedTokens): number {
  if (tokens.issuedAt === undefined) return HOSTED_REFRESH_LEAD_SECONDS
  return Math.min(HOSTED_REFRESH_LEAD_SECONDS, (tokens.expiresAt - tokens.issuedAt) / 4)
}
const RETRY_MS = 5_000

const loopbackHosts = new Set(["127.0.0.1", "localhost", "[::1]"])

/** Only https, or http to this machine (a test provider beside the gateway). */
function allowedUrl(value: string): URL {
  const url = new URL(value)
  if (url.protocol === "https:") return url
  if (url.protocol === "http:" && loopbackHosts.has(url.hostname)) return url
  throw new HostedSignInError(
    "provider_mismatch",
    `refusing a non-https address: ${url.origin}`,
  )
}

/** The http(s) origin a gateway URL (ws, wss, http or https) is served at. */
export function gatewayOrigin(url: string): string {
  const parsed = new URL(url)
  if (parsed.protocol === "ws:") parsed.protocol = "http:"
  else if (parsed.protocol === "wss:") parsed.protocol = "https:"
  return parsed.origin
}

function base64url(bytes: Uint8Array): string {
  let text = ""
  for (const byte of bytes) text += String.fromCharCode(byte)
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "")
}

function randomText(length = 32): string {
  return base64url(globalThis.crypto.getRandomValues(new Uint8Array(length)))
}

async function challengeOf(verifier: string): Promise<string> {
  const digest = await globalThis.crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(verifier),
  )
  return base64url(new Uint8Array(digest))
}

/** The `exp` and `iat` of a JWT, read without verifying it: the gateway verifies, this only schedules. */
export function tokenTimes(token: string): { expiresAt: number; issuedAt?: number } {
  const payload = token.split(".")[1]
  if (!payload)
    throw new HostedSignInError("provider_mismatch", "the provider's token is not a JWT")
  let text: string
  try {
    text = atob(payload.replace(/-/g, "+").replace(/_/g, "/"))
  } catch {
    throw new HostedSignInError("provider_mismatch", "the provider's token is not a JWT")
  }
  const parsed = parseUniqueJson(text)
  if (typeof parsed !== "object" || parsed === null)
    throw new HostedSignInError("provider_mismatch", "the provider's token is not a JWT")
  const claims = parsed as { exp?: unknown; iat?: unknown }
  if (typeof claims.exp !== "number" || !Number.isFinite(claims.exp))
    throw new HostedSignInError("provider_mismatch", "the provider's token has no expiry")
  return {
    expiresAt: claims.exp,
    issuedAt:
      typeof claims.iat === "number" && claims.iat < claims.exp ? claims.iat : undefined,
  }
}

/**
 * Read which provider a gateway signs its members in with. `undefined` when
 * the gateway is not a hosted organization gateway (it answers 404).
 */
export async function discoverHostedSignIn(
  gatewayUrl: string,
  fetcher: Fetch = globalThis.fetch,
): Promise<IdentityProviderDiscovery | undefined> {
  const origin = gatewayOrigin(gatewayUrl)
  let answer: Response
  try {
    answer = await fetcher(`${origin}/.well-known/nessa-identity`, {
      headers: { accept: "application/json" },
      redirect: "error",
    })
  } catch {
    throw new HostedSignInError(
      "provider_unreachable",
      "the gateway could not be reached",
    )
  }
  if (answer.status === 404) return undefined
  if (!answer.ok)
    throw new HostedSignInError(
      "provider_unreachable",
      `the gateway answered ${answer.status}`,
    )
  const body = (parseUniqueJson(await answer.text()) ??
    {}) as Partial<IdentityProviderDiscovery>
  if (
    typeof body.issuer !== "string" ||
    typeof body.clientId !== "string" ||
    typeof body.audience !== "string" ||
    !Array.isArray(body.scopes)
  )
    throw new HostedSignInError(
      "provider_mismatch",
      "the gateway's sign-in description is malformed",
    )
  allowedUrl(body.issuer)
  return body as IdentityProviderDiscovery
}

/** What a sign-in keeps while the person is at the provider: no token, only the PKCE verifier and state. */
export type HostedAuthorizationRequest = {
  state: string
  verifier: string
  redirectUri: string
}

/** A pending browser sign-in: open `url`, then hand the redirect back to `complete`. */
export type PendingHostedSignIn = {
  url: string
  complete(redirectedTo: string): Promise<HostedTokens>
}

/**
 * One gateway's sign-in. Holds that gateway's tokens and hands them only to
 * connections to that gateway's origin.
 */
export class HostedSignIn {
  private metadata: ProviderMetadata | undefined
  private refreshing: Promise<HostedTokens> | undefined
  readonly key: string
  private readonly slot: Slot

  private constructor(
    readonly origin: string,
    readonly descriptor: IdentityProviderDiscovery,
    private readonly store: HostedTokenStore,
    private readonly fetcher: Fetch,
    private readonly now: () => number,
  ) {
    this.key = `${origin}#${descriptor.audience}`
    this.slot = slotOf(store, this.key)
  }

  /** Sign-in for the gateway at `gatewayUrl`, or `undefined` when it is not hosted. */
  static async forGateway(
    gatewayUrl: string,
    options: {
      /** The clock, in milliseconds since the epoch. */
      now: () => number
      store?: HostedTokenStore
      fetch?: Fetch
    },
  ): Promise<HostedSignIn | undefined> {
    const fetcher = options.fetch ?? ((input, init) => globalThis.fetch(input, init))
    const descriptor = await discoverHostedSignIn(gatewayUrl, fetcher)
    if (!descriptor) return undefined
    return new HostedSignIn(
      gatewayOrigin(gatewayUrl),
      descriptor,
      options.store ?? new MemoryHostedTokenStore(),
      fetcher,
      options.now,
    )
  }

  private async provider(): Promise<ProviderMetadata> {
    if (this.metadata) return this.metadata
    const issuer = this.descriptor.issuer.replace(/\/$/, "")
    let answer: Response
    try {
      answer = await this.fetcher(`${issuer}/.well-known/openid-configuration`, {
        redirect: "error",
      })
    } catch {
      throw new HostedSignInError(
        "provider_unreachable",
        "the identity provider could not be reached",
      )
    }
    if (!answer.ok)
      throw new HostedSignInError(
        "provider_unreachable",
        `the identity provider answered ${answer.status}`,
      )
    const body = (parseUniqueJson(await answer.text()) ?? {}) as Record<string, unknown>
    if (body.issuer !== this.descriptor.issuer)
      throw new HostedSignInError(
        "provider_mismatch",
        "the provider names another issuer",
      )
    if (
      typeof body.authorization_endpoint !== "string" ||
      typeof body.token_endpoint !== "string"
    )
      throw new HostedSignInError(
        "provider_mismatch",
        "the provider's description is incomplete",
      )
    this.metadata = {
      authorizationEndpoint: allowedUrl(body.authorization_endpoint).href,
      tokenEndpoint: allowedUrl(body.token_endpoint).href,
    }
    return this.metadata
  }

  /** Start a browser sign-in that returns to `redirectUri` (a loopback or app URL). */
  async begin(redirectUri: string): Promise<PendingHostedSignIn> {
    const { url, request } = await this.authorization(redirectUri)
    return { url, complete: (redirectedTo) => this.complete(request, redirectedTo) }
  }

  /**
   * The authorization URL to send the person to, and the request to keep
   * until they come back. A page that navigates away keeps `request` (it
   * holds the PKCE verifier, never a token) and hands it to `complete`.
   */
  async authorization(
    redirectUri: string,
  ): Promise<{ url: string; request: HostedAuthorizationRequest }> {
    const provider = await this.provider()
    const verifier = randomText(48)
    const state = randomText(24)
    const url = new URL(provider.authorizationEndpoint)
    const query = url.searchParams
    query.set("response_type", "code")
    query.set("client_id", this.descriptor.clientId)
    query.set("redirect_uri", redirectUri)
    query.set("scope", this.descriptor.scopes.join(" "))
    query.set("state", state)
    query.set("code_challenge", await challengeOf(verifier))
    query.set("code_challenge_method", "S256")
    for (const each of this.descriptor.authorizeParameters ?? [])
      if (!query.has(each.name)) query.set(each.name, each.value)
    return { url: url.href, request: { state, verifier, redirectUri } }
  }

  async verifyRedirect(
    redirectUri: string,
    options?: { readonly probe?: HostedRedirectProbe },
  ): Promise<void> {
    const { url: probeUrl } = await this.authorization(redirectUri)
    let probed: HostedRedirectProbeAnswer | null | undefined
    if (options?.probe) {
      try {
        probed = await options.probe(probeUrl)
      } catch {
        return
      }
    } else {
      try {
        const answer = await this.fetcher(probeUrl, {
          method: "GET",
          redirect: "manual",
          credentials: "omit",
          signal: AbortSignal.timeout(PROBE_TIMEOUT_MS),
        })
        if (answer.type === "opaqueredirect" || answer.ok) {
          await answer.body?.cancel().catch(() => {})
          return
        }
        const body =
          answer.status === 400
            ? await readBoundedText(answer, PROBE_BODY_LIMIT)
            : (await answer.body?.cancel().catch(() => {}), undefined)
        probed = {
          status: answer.status,
          location: answer.headers.get("location"),
          contentType: answer.headers.get("content-type"),
          body,
        }
      } catch {
        return
      }
    }
    if (probed && authorizeProbeRefused(probed, probeUrl))
      throw new HostedSignInError("redirect_refused", HOSTED_REDIRECT_REFUSED_MESSAGE)
  }

  async complete(
    request: HostedAuthorizationRequest,
    redirectedTo: string,
  ): Promise<HostedTokens> {
    const back = new URL(redirectedTo)
    if (back.searchParams.get("state") !== request.state)
      throw new HostedSignInError(
        "state_mismatch",
        "the sign-in came back for another request",
      )
    const code = back.searchParams.get("code")
    if (!code) {
      const error = back.searchParams.get("error")
      const description = back.searchParams.get("error_description")
      if (isRedirectRefusal(error, description))
        throw new HostedSignInError("redirect_refused", HOSTED_REDIRECT_REFUSED_MESSAGE)
      throw new HostedSignInError(
        "refused",
        description ?? error ?? "the provider did not sign you in",
      )
    }
    const began = this.slot.generation
    const tokens = await this.exchange({
      grant_type: "authorization_code",
      code,
      redirect_uri: request.redirectUri,
      code_verifier: request.verifier,
    })
    await holding(this.slot, async () => {
      if (this.slot.generation !== began)
        throw new HostedSignInError(
          "superseded",
          "a sign-out or a newer sign-in replaced this sign-in",
        )
      this.slot.generation += 1
      await this.store.save(this.key, tokens)
    })
    return tokens
  }

  private async exchange(form: Record<string, string>): Promise<HostedTokens> {
    const provider = await this.provider()
    let answer: Response
    try {
      answer = await this.fetcher(provider.tokenEndpoint, {
        method: "POST",
        headers: {
          "content-type": "application/x-www-form-urlencoded",
          accept: "application/json",
        },
        body: new URLSearchParams({
          ...form,
          client_id: this.descriptor.clientId,
        }).toString(),
        redirect: "error",
      })
    } catch {
      throw new HostedSignInError(
        "provider_unreachable",
        "the identity provider could not be reached",
      )
    }
    const parsed = parseUniqueJson(await answer.text().catch(() => ""))
    const body =
      typeof parsed === "object" && parsed !== null
        ? (parsed as Record<string, unknown>)
        : {}
    if (answer.status === 429 || answer.status >= 500) {
      if (body.error === "invalid_grant")
        throw new HostedSignInError(
          "refused",
          "the identity provider refused the sign-in",
        )
      throw new HostedSignInError(
        "provider_unreachable",
        `the identity provider answered ${answer.status}`,
      )
    }
    if (
      !answer.ok &&
      form.grant_type === "authorization_code" &&
      isRedirectRefusal(body.error, body.error_description)
    )
      throw new HostedSignInError("redirect_refused", HOSTED_REDIRECT_REFUSED_MESSAGE)
    if (!answer.ok && body.error === "invalid_grant")
      throw new HostedSignInError("refused", "the identity provider refused the sign-in")
    if (!answer.ok)
      throw new HostedSignInError(
        "provider_mismatch",
        `the identity provider answered ${answer.status}`,
      )
    const token = body[this.descriptor.presentedToken]
    if (typeof token !== "string")
      throw new HostedSignInError(
        "provider_mismatch",
        "the identity provider returned no token for this gateway",
      )
    return {
      token,
      refreshToken:
        typeof body.refresh_token === "string" ? body.refresh_token : undefined,
      ...tokenTimes(token),
    }
  }

  /** The tokens held now, if any. */
  async tokens(): Promise<HostedTokens | undefined> {
    return holding(this.slot, () => this.store.load(this.key))
  }

  /** Hold `tokens` for this gateway (a host that ran the code exchange itself). */
  async hold(tokens: HostedTokens): Promise<void> {
    await holding(this.slot, () => {
      this.slot.generation += 1
      return this.store.save(this.key, tokens)
    })
  }

  /** Forget this gateway's tokens, once any refresh that is out has finished. */
  async signOut(): Promise<void> {
    await holding(this.slot, () => {
      this.slot.generation += 1
      return this.store.save(this.key, undefined)
    })
  }

  /** Trade the refresh token for new tokens now. */
  refresh(): Promise<HostedTokens> {
    return this.current(true)
  }

  /** A current token, refreshed first when it is near its expiry. */
  async token(): Promise<string> {
    return (await this.current(false)).token
  }

  /**
   * The held tokens, refreshed first when `force` or near expiry. One
   * refresh at a time, and the tokens stay held from the read through the
   * provider's answer to the write: refresh tokens are often single-use.
   */
  private current(force: boolean): Promise<HostedTokens> {
    const run = () =>
      holding(this.slot, async () => {
        const held = await this.store.load(this.key)
        if (!held)
          throw new HostedSignInError("signed_out", "sign in to this organization first")
        const nowSeconds = this.now() / 1000
        if (!force && held.expiresAt - nowSeconds > refreshLead(held)) return held
        if (!held.refreshToken) {
          if (!force && held.expiresAt > nowSeconds) return held
          throw new HostedSignInError("signed_out", "sign in to this organization again")
        }
        let tokens: HostedTokens
        try {
          tokens = await this.exchange({
            grant_type: "refresh_token",
            refresh_token: held.refreshToken,
          })
        } catch (error) {
          if (error instanceof HostedSignInError && error.code === "refused")
            await this.store.save(this.key, undefined)
          throw error
        }
        tokens.refreshToken ??= held.refreshToken
        await this.store.save(this.key, tokens)
        return tokens
      })
    if (!force) return run()
    this.refreshing ??= run().finally(() => {
      this.refreshing = undefined
    })
    return this.refreshing
  }

  /**
   * The credential source a client connects with: a current token, and
   * only for a connection to this gateway's origin.
   */
  credentialSource(): CredentialSource {
    return {
      load: async ({ url }) => {
        if (gatewayOrigin(url) !== this.origin)
          throw new NessaCredentialUnavailableError(
            "This sign-in belongs to another gateway; its token is not sent here",
          )
        try {
          return await this.token()
        } catch (error) {
          throw new NessaCredentialUnavailableError(
            error instanceof Error ? error.message : "sign in to this organization again",
          )
        }
      },
    }
  }

  /**
   * Keep a connected session signed in: shortly before the token
   * expires, get a new one from the provider and hand it to the gateway with
   * session.refresh. Returns a stop function. `onSignedOut` hears when the
   * provider refuses, so the host can show sign-in again. A provider that
   * issued no refresh token has nothing to trade: the token is used until it
   * expires, and `onSignedOut` hears at that moment, not before.
   */
  keepFresh(
    session: { refresh(params: { identityToken: string }): Promise<unknown> },
    options: {
      onSignedOut?: (error: Error) => void
      setTimer?: (ms: number, run: () => void) => () => void
    } = {},
  ): () => void {
    const now = this.now
    const setTimer =
      options.setTimer ??
      ((ms, run) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      })
    let stopped = false
    let cancel = () => {}
    const arm = async (afterMs?: number) => {
      if (stopped) return
      const held = await this.tokens()
      if (!held || stopped) return
      const lead = held.refreshToken ? refreshLead(held) : 0
      const due = afterMs ?? Math.max(0, (held.expiresAt - lead) * 1000 - now())
      cancel = setTimer(due, () => void run())
    }
    const run = async () => {
      if (stopped) return
      try {
        const tokens = await this.refresh()
        if (stopped) return
        await session.refresh({ identityToken: tokens.token })
        await arm()
      } catch (error) {
        if (
          error instanceof HostedSignInError &&
          (error.code === "refused" || error.code === "signed_out")
        ) {
          options.onSignedOut?.(error)
          return
        }
        if (refusalCode(error) === "unauthorized") {
          options.onSignedOut?.(error as Error)
          return
        }
        const held = await this.tokens()
        if (held && held.expiresAt * 1000 > now()) await arm(RETRY_MS)
        else
          options.onSignedOut?.(error instanceof Error ? error : new Error(String(error)))
      }
    }
    void arm()
    return () => {
      stopped = true
      cancel()
    }
  }
}
