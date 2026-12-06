/**
 * GitHub's device flow, on this machine, for the stress check's `github`
 * step: the three calls the gateway makes (`crates/nessa-gateway/src/github`)
 * answered as GitHub documents them, with the person's side — entering the
 * code on github.com — done by `approve()`.
 *
 * ```text
 *   POST /login/device/code         a device code and the user code to show
 *   POST /login/oauth/access_token  authorization_pending until approve(),
 *                                   then the token, once per code
 *   GET  /user                      the account, for that token only
 *   GET  /repos/nessalabs/nessa-agent   the repository, by name
 *   GET  /repositories/{id}         the same repository, by GitHub's id
 *   GET  /repositories/{id}/issues  its issues changed since `since`, oldest
 *                                   created first, a pull request among them
 *   GET  /repositories/{id}/issues/{n}  one of them, or 404
 *   GET  /repos/nessalabs/nessa-agent/issues/{n}[/timeline]  one issue, and
 *                                   issue 1's timeline naming pull request 3
 *   GET  /repos/nessalabs/nessa-agent/pulls/3[/reviews]  that pull request
 *                                   and one approval
 *   GET  /repos/nessalabs/nessa-agent/commits/{sha}/check-runs  its checks,
 *                                   one running until `finishChecks()`
 *   GET  /repos/nessalabs/nessa-agent/commits/{sha}/status  one commit
 *                                   status, for a repository that reports
 *                                   through the status API
 *   POST /settings/apps/new?state=  GitHub's manifest flow (also under
 *                                   /organizations/{org}/): a page whose
 *                                   Create button posts to
 *   POST /settings/apps/create      which sends the browser to the
 *                                   manifest's redirect_url with a code and
 *                                   the state
 *   POST /app-manifests/{code}/conversions  the App, once per code, with a
 *                                   new RSA key
 *   GET  /app/installations/{id}    an installation of the App the JWT names
 *   POST /app/installations/{id}/access_tokens  an installation token
 * ```
 *
 * The two App calls verify the RS256 JWT against the App's own public key
 * and refuse it as GitHub does (401) when the signature, issuer or times are
 * wrong. `install(account)` installs the last App made on an account and
 * answers the installation id; `appOutage(true)` makes the App calls answer
 * 503.
 *
 * Every answer carries GitHub's `Date` (its own clock, `clockBehindSeconds`
 * behind this machine's) and its rate-limit headers. A JSON answer carries
 * an `ETag`, and a read that sends it back as `If-None-Match` is answered
 * `304 Not Modified` (counted in `calls.notModified`).
 *
 * The issues are what a project that takes its issues from the repository
 * mirrors (nessa-agent#1540); `editIssue` changes one as a person on GitHub
 * would, moving its `updated_at` on.
 *
 * `app(file)` writes the app description the gateway reads from
 * `NESSA_GITHUB_APP`, naming this server for both GitHub's web and its API.
 * Each code is a new one and the last is the one approved; a token is only
 * ever handed out for an approved code, and `token` is the one it hands out.
 */
import {
  createHash,
  createPublicKey,
  generateKeyPairSync,
  randomBytes,
  verify,
} from "node:crypto"
import { createServer } from "node:http"
import { writeFileSync } from "node:fs"

/** The account the fake signs in. */
export const FAKE_ACCOUNT = { id: 4242, login: "stress-octo" }
/**
 * Where the window asks for an account's picture (the desktop's
 * `githubAvatarUrl`), and the picture the page is answered with there: a
 * 56px grey square, so nothing leaves the machine.
 */
export const GITHUB_AVATARS = "https://avatars.githubusercontent.com/u"
export const FAKE_AVATAR = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAADgAAAA4CAIAAAAn5KxJAAAAP0lEQVR42u3OMQ0AAAwDoEqv9B5TsQQUkD4RUVFRUVFRUVFRUVFRUVFRUVFRUVFRUVFRUVFRUVFRUVFRUVHRM4zeYQ8NTLd/AAAAAElFTkSuQmCC",
  "base64",
)
/** The repository the fake serves, by name and by GitHub's id. */
export const FAKE_REPOSITORY = { id: 9001, fullName: "nessalabs/nessa-agent" }
/** Its issues when the fake starts: open, closed, and a pull request. */
const SEED_ISSUES = [
  {
    number: 1,
    title: "Export button does nothing on Safari",
    body: "Steps\r\n1. open the export menu",
    state: "open",
  },
  {
    number: 2,
    title: "Old crash on launch",
    body: "Fixed long ago.",
    state: "closed",
    state_reason: "completed",
  },
  {
    number: 3,
    title: "Pull request, not an issue",
    body: "",
    state: "open",
    pull_request: {},
  },
]
/** The fake app's identity, as the released app file names it. */
const CLIENT_ID = "Iv1.stressfake"
const SLUG = "nessa-stress"

/** Starts the fake on a free loopback port. Resolves with its controls. */
export async function startFakeGithub({
  clientId = CLIENT_ID,
  slug = SLUG,
  clockBehindSeconds = 0,
} = {}) {
  const token = `ghu_${randomBytes(18).toString("hex")}`
  const codes = new Map()
  let latest = null
  let repositoryCount = 1
  let repositoryFailure = false
  const calls = {
    device: 0,
    poll: 0,
    user: 0,
    repository: 0,
    issues: 0,
    linked: 0,
    notModified: 0,
  }
  const manifests = new Map()
  const apps = new Map()
  const installations = new Map()
  let lastApp = null
  let appOutage = false
  const appCalls = { conversions: 0, installation: 0, tokens: 0, refused: 0 }
  const installationTokens = []
  const appFor = (request) => {
    const bearer = /^Bearer (.+)$/.exec(request.headers.authorization ?? "")?.[1]
    const [header, claims, signature] = bearer?.split(".") ?? []
    if (!signature) return null
    let read
    try {
      const head = JSON.parse(Buffer.from(header, "base64url").toString())
      read = JSON.parse(Buffer.from(claims, "base64url").toString())
      if (head.alg !== "RS256") return null
    } catch {
      return null
    }
    const app = apps.get(Number(read.iss))
    if (!app || typeof read.iss !== "string") return null
    const signed = verify(
      "sha256",
      Buffer.from(`${header}.${claims}`),
      app.publicKey,
      Buffer.from(signature, "base64url"),
    )
    const at = githubNow()
    const fresh =
      Number.isInteger(read.iat) &&
      Number.isInteger(read.exp) &&
      read.iat <= at + 60 &&
      read.exp > at &&
      read.exp - read.iat <= 660
    return signed && fresh ? app : null
  }
  const head = "a".repeat(40)
  let checksDone = false
  const githubNow = () => Math.floor(Date.now() / 1000) - clockBehindSeconds
  let clock = githubNow() - 3600
  const iso = (seconds) => new Date(seconds * 1000).toISOString().replace(/\.\d+Z$/, "Z")
  const stamp = () => iso((clock += 1))
  const now = () => iso((clock = Math.max(clock + 1, githubNow())))
  const issues = new Map(
    SEED_ISSUES.map((issue) => [
      issue.number,
      {
        ...issue,
        state_reason: issue.state_reason ?? null,
        updated_at: stamp(),
        html_url: `https://github.com/${FAKE_REPOSITORY.fullName}/issues/${issue.number}`,
      },
    ]),
  )
  const repository = { id: FAKE_REPOSITORY.id, full_name: FAKE_REPOSITORY.fullName }
  const json = (response, status, body) => {
    const text = JSON.stringify(body)
    const headers = {
      "content-type": "application/json",
      date: new Date(githubNow() * 1000).toUTCString(),
      "x-ratelimit-limit": "5000",
      "x-ratelimit-remaining": "4999",
      "x-ratelimit-reset": String(githubNow() + 3600),
    }
    const request = response.req
    if (status === 200 && request.method === "GET") {
      const etag = `"${createHash("sha256").update(text).digest("hex").slice(0, 32)}"`
      headers.etag = etag
      if (request.headers["if-none-match"] === etag) {
        calls.notModified += 1
        response.writeHead(304, headers)
        return response.end()
      }
    }
    response.writeHead(status, headers)
    response.end(text)
  }
  const server = createServer((request, response) => {
    let body = ""
    request.on("data", (chunk) => (body += chunk))
    request.on("end", () => {
      const form = new URLSearchParams(body)
      const url = new URL(request.url ?? "/", "http://fake")
      if (request.method === "POST" && url.pathname === "/login/device/code") {
        calls.device += 1
        if (form.get("client_id") !== clientId)
          return json(response, 200, { error: "unauthorized_client" })
        const deviceCode = randomBytes(12).toString("hex")
        const userCode = `${letters(4)}-${letters(4)}`
        codes.set(deviceCode, { userCode, approved: false, taken: false })
        latest = deviceCode
        return json(response, 200, {
          device_code: deviceCode,
          user_code: userCode,
          verification_uri: `${base}/login/device`,
          expires_in: 900,
          interval: 1,
        })
      }
      if (request.method === "POST" && url.pathname === "/login/oauth/access_token") {
        calls.poll += 1
        const code = codes.get(form.get("device_code") ?? "")
        if (
          form.get("client_id") !== clientId ||
          form.get("grant_type") !== "urn:ietf:params:oauth:grant-type:device_code" ||
          !code ||
          code.taken
        )
          return json(response, 200, { error: "incorrect_device_code" })
        if (!code.approved) return json(response, 200, { error: "authorization_pending" })
        code.taken = true
        return json(response, 200, {
          access_token: token,
          token_type: "bearer",
          scope: "",
        })
      }
      const manifestForm = /^(?:\/organizations\/([^/]+))?\/settings\/apps\/new$/.exec(
        url.pathname,
      )
      if (request.method === "POST" && manifestForm) {
        let manifest
        try {
          manifest = JSON.parse(form.get("manifest") ?? "")
        } catch {
          return json(response, 422, { message: "manifest is not JSON" })
        }
        const code = randomBytes(10).toString("hex")
        manifests.set(code, {
          manifest,
          owner: manifestForm[1] ?? FAKE_ACCOUNT.login,
          state: url.searchParams.get("state") ?? "",
          created: false,
        })
        response.writeHead(200, { "content-type": "text/html; charset=utf-8" })
        return response.end(
          `<!doctype html><title>Create GitHub App</title><h1>Create GitHub App</h1><form method=post action="/settings/apps/create"><input type=hidden name=code value="${code}"><button>Create GitHub App</button></form>`,
        )
      }
      if (request.method === "POST" && url.pathname === "/settings/apps/create") {
        const code = form.get("code") ?? ""
        const made = manifests.get(code)
        if (!made || made.created) return json(response, 404, { message: "Not Found" })
        made.created = true
        const back = new URL(made.manifest.redirect_url)
        back.searchParams.set("code", code)
        back.searchParams.set("state", made.state)
        response.writeHead(302, { location: back.toString() })
        return response.end()
      }
      const conversion = /^\/app-manifests\/([^/]+)\/conversions$/.exec(url.pathname)
      if (request.method === "POST" && conversion) {
        appCalls.conversions += 1
        const made = manifests.get(conversion[1])
        if (!made?.created) return json(response, 404, { message: "Not Found" })
        manifests.delete(conversion[1])
        const { privateKey, publicKey } = generateKeyPairSync("rsa", {
          modulusLength: 2048,
          privateKeyEncoding: { type: "pkcs1", format: "pem" },
          publicKeyEncoding: { type: "spki", format: "pem" },
        })
        const id = 100_000 + apps.size + 1
        const app = {
          id,
          slug: `nessa-team-${id}`,
          owner: made.owner,
          manifest: made.manifest,
          publicKey: createPublicKey(publicKey),
        }
        apps.set(id, app)
        lastApp = app
        return json(response, 201, {
          id,
          slug: app.slug,
          owner: { login: app.owner },
          name: made.manifest.name,
          client_id: `Iv23.${id}`,
          client_secret: randomBytes(20).toString("hex"),
          webhook_secret: null,
          pem: privateKey,
        })
      }
      const installed = /^\/app\/installations\/(\d+)(\/access_tokens)?$/.exec(
        url.pathname,
      )
      if (installed) {
        if (appOutage) return json(response, 503, { message: "Service Unavailable" })
        const app = appFor(request)
        if (!app) {
          appCalls.refused += 1
          return json(response, 401, { message: "A JSON web token could not be decoded" })
        }
        const installation = installations.get(Number(installed[1]))
        if (!installation || installation.app !== app.id)
          return json(response, 404, { message: "Not Found" })
        if (!installed[2] && request.method === "GET") {
          appCalls.installation += 1
          return json(response, 200, {
            id: installation.id,
            app_id: app.id,
            account: { login: installation.account },
          })
        }
        if (installed[2] && request.method === "POST") {
          appCalls.tokens += 1
          const issued = `ghs_${randomBytes(18).toString("hex")}`
          installationTokens.push({ installation: installation.id, token: issued })
          return json(response, 201, {
            token: issued,
            expires_at: iso(githubNow() + 3600),
          })
        }
      }
      if (request.method === "GET" && url.pathname === "/user") {
        calls.user += 1
        if (request.headers.authorization !== `Bearer ${token}`)
          return json(response, 401, { message: "Bad credentials" })
        return json(response, 200, FAKE_ACCOUNT)
      }
      if (request.method === "GET" && url.pathname === "/repos/nessalabs/nessa-agent") {
        calls.repository += 1
        if (request.headers.authorization !== `Bearer ${token}`)
          return json(response, 401, { message: "Bad credentials" })
        return json(response, 200, repository)
      }
      const named = `/repos/${FAKE_REPOSITORY.fullName}/`
      if (request.method === "GET" && url.pathname.startsWith(named)) {
        if (request.headers.authorization !== `Bearer ${token}`)
          return json(response, 401, { message: "Bad credentials" })
        calls.linked += 1
        const rest = url.pathname.slice(named.length)
        const issue = rest.match(/^issues\/(\d+)$/)
        if (issue && issues.has(Number(issue[1])))
          return json(response, 200, issues.get(Number(issue[1])))
        if (rest === "issues/1/timeline")
          return json(response, 200, [
            { event: "labeled" },
            {
              event: "cross-referenced",
              source: {
                issue: {
                  number: 3,
                  pull_request: {},
                  repository: { full_name: FAKE_REPOSITORY.fullName },
                },
              },
            },
          ])
        if (/^issues\/\d+\/timeline$/.test(rest)) return json(response, 200, [])
        if (rest === "pulls/3")
          return json(response, 200, {
            state: "open",
            draft: false,
            title: "Fix the export menu on Safari",
            commits: 2,
            base: { ref: "main" },
            head: { sha: head },
            mergeable: true,
            merged: false,
            merged_at: null,
          })
        if (rest === "pulls/3/reviews")
          return json(response, 200, [
            { user: { login: "stress-reviewer" }, state: "APPROVED" },
          ])
        if (rest === `commits/${head}/status`)
          return json(response, 200, {
            state: "success",
            total_count: 1,
            statuses: [
              {
                context: "ci/legacy",
                state: "success",
                created_at: "2026-11-30T10:00:00Z",
                updated_at: "2026-11-30T10:01:05Z",
              },
            ],
          })
        if (rest === `commits/${head}/check-runs`)
          return json(response, 200, {
            total_count: 2,
            check_runs: [
              {
                name: "Unit tests",
                status: "completed",
                conclusion: "success",
                started_at: "2026-11-30T10:00:00Z",
                completed_at: "2026-11-30T10:06:12Z",
              },
              checksDone
                ? {
                    name: "Desktop stress",
                    status: "completed",
                    conclusion: "success",
                    started_at: "2026-11-30T10:00:00Z",
                    completed_at: "2026-11-30T10:09:41Z",
                  }
                : { name: "Desktop stress", status: "in_progress", conclusion: null },
            ],
          })
      }
      const byId = `/repositories/${FAKE_REPOSITORY.id}`
      if (request.method === "GET" && url.pathname.startsWith(byId)) {
        if (request.headers.authorization !== `Bearer ${token}`)
          return json(response, 401, { message: "Bad credentials" })
        calls.issues += 1
        if (url.pathname === byId) return json(response, 200, repository)
        if (url.pathname === `${byId}/issues`) {
          const since = url.searchParams.get("since")
          const perPage = Number(url.searchParams.get("per_page") ?? 30)
          const page = Number(url.searchParams.get("page") ?? 1)
          const changed = [...issues.values()]
            .filter((issue) => !since || issue.updated_at >= since)
            .sort((a, b) => a.number - b.number)
          return json(response, 200, changed.slice((page - 1) * perPage, page * perPage))
        }
        const one = url.pathname.match(/\/issues\/(\d+)$/)
        if (one && issues.has(Number(one[1])))
          return json(response, 200, issues.get(Number(one[1])))
      }
      if (request.method === "GET" && url.pathname.startsWith("/user/installations")) {
        if (request.headers.authorization !== `Bearer ${token}`)
          return json(response, 401, {})
        if (repositoryFailure) return json(response, 503, {})
        if (url.pathname === "/user/installations")
          return json(response, 200, {
            total_count: 1,
            installations: [{ id: 77, app_slug: slug, suspended_at: null }],
          })
        if (url.pathname === "/user/installations/77/repositories")
          return json(response, 200, {
            total_count: repositoryCount,
            repositories: Array.from({ length: repositoryCount }, (_, i) => ({
              id: 42 + i,
              full_name: `owner/repo${i}`,
              private: false,
              archived: false,
            })),
          })
      }
      json(response, 404, { message: "Not Found" })
    })
  })
  await new Promise((listening) => server.listen(0, "127.0.0.1", listening))
  const base = `http://127.0.0.1:${server.address().port}`
  return {
    token,
    calls,
    repositories(count, failed = false) {
      repositoryCount = count
      repositoryFailure = failed
    },
    /** A person on GitHub changes issue `number`: its `updated_at` is now. */
    editIssue(number, changes) {
      const issue = issues.get(number)
      if (!issue) throw new Error(`no issue ${number}`)
      Object.assign(issue, changes, { updated_at: now() })
    },
    /** The running check on pull request 3 finishes, and passes. */
    finishChecks() {
      checksDone = true
    },
    /** The code the last device-code call handed out, or null. */
    userCode: () => (latest ? codes.get(latest).userCode : null),
    base,
    verificationUri: `${base}/login/device`,
    installUrl: `${base}/apps/${slug}/installations/new`,
    /** The person enters the last code on GitHub and approves the app. */
    approve() {
      if (!latest) throw new Error("no code was asked for")
      codes.get(latest).approved = true
    },
    appCalls,
    /** Every installation token handed out, oldest first. */
    installationTokens: () => installationTokens.map((each) => ({ ...each })),
    /** The App the last conversion made, as GitHub holds it, or null. */
    lastApp: () =>
      lastApp && {
        id: lastApp.id,
        slug: lastApp.slug,
        owner: lastApp.owner,
        manifest: lastApp.manifest,
      },
    /** Installs the last App made on `account`; answers the installation id. */
    install(account) {
      if (!lastApp) throw new Error("no App was made")
      const id = 50_000 + installations.size + 1
      installations.set(id, { id, app: lastApp.id, account })
      return id
    },
    /** While on, every App call answers 503. */
    appOutage(on) {
      appOutage = on
    },
    /** Writes the app description the gateway reads from `NESSA_GITHUB_APP`. */
    app(file, { webUrl = base } = {}) {
      writeFileSync(file, JSON.stringify({ clientId, slug, webUrl, apiUrl: base }))
      return file
    },
    close: () => new Promise((closed) => server.close(closed)),
  }
}

/** `n` letters of the kind GitHub's user codes are made of. */
function letters(n) {
  const alphabet = "BCDFGHJKLMNPQRSTVWXZ"
  return [...randomBytes(n)].map((byte) => alphabet[byte % alphabet.length]).join("")
}

/** Hermetic provider placeholders; the disposable vault never reads an OS store. */
export function disposableGithubEnvironment() {
  return {
    ANTHROPIC_API_KEY: "signed-out-gateway-placeholder",
    OPENAI_API_KEY: "signed-out-gateway-placeholder",
  }
}
