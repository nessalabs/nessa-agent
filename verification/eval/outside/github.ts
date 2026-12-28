import { createHmac, generateKeyPairSync, randomBytes, randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { FAKE_LOGIN, FAKE_REPO, startFakeGithub } from "../issues/fake-github.ts"
import { json, objectOf, type Answer, type Asked } from "./http.ts"

const WEBHOOK_SECRET = "local-github-webhook-secret"
const CLIENT_ID = "Iv23.localwebsite"
const CLIENT_SECRET = "local-github-client-secret"

export const PLACES = [
  { id: 41, account: { login: FAKE_LOGIN, type: "User" } },
  { id: 42, account: { login: "nessalabs", type: "Organization" } },
] as const

export const GITHUB_EVENTS = ["push", "issue", "failed-check", "uninstall"] as const
export type GithubEvent = (typeof GITHUB_EVENTS)[number]

export type GithubSettings = {
  readonly port: number
  readonly address: string
  readonly website: string
  readonly folder: string
}

const escaped = (text: string) =>
  text.replace(/[&<>"']/g, (letter) => `&#${letter.charCodeAt(0)};`)

const page = (title: string, body: string): Answer => ({
  status: 200,
  html: `<!doctype html><meta charset="utf-8"><title>${title}</title><style>body{font:16px system-ui;max-width:36rem;margin:4rem auto;padding:0 1rem}button,a.go{font:inherit;padding:.5rem 1rem}</style><h1>${title}</h1><p>This is a stand-in on your computer, not github.com.</p>${body}`,
})

function keyIn(folder: string): string {
  const file = join(folder, "github-app.pem")
  if (!existsSync(file)) {
    const { privateKey } = generateKeyPairSync("rsa", { modulusLength: 2048 })
    writeFileSync(file, privateKey.export({ type: "pkcs8", format: "pem" }), {
      mode: 0o600,
    })
  }
  return readFileSync(file, "utf8")
}

function eventOf(kind: GithubEvent): readonly [string, object] {
  const repository = {
    id: FAKE_REPO.id,
    full_name: FAKE_REPO.fullName,
    default_branch: "main",
  }
  const common = {
    repository,
    installation: { id: 42 },
    sender: { login: FAKE_LOGIN },
  }
  const html_url = `https://github.com/${FAKE_REPO.fullName}`
  switch (kind) {
    case "push":
      return [
        "push",
        {
          ...common,
          ref: "refs/heads/main",
          commits: [{ id: "a".repeat(40), message: "A local push" }],
        },
      ]
    case "issue":
      return [
        "issues",
        {
          ...common,
          action: "opened",
          issue: {
            number: 1,
            title: "A local issue",
            body: "Sent by the stand-in",
            state: "open",
            html_url,
            user: { login: FAKE_LOGIN },
          },
        },
      ]
    case "failed-check":
      return [
        "workflow_run",
        {
          ...common,
          action: "completed",
          workflow_run: {
            id: 1,
            name: "Local checks",
            head_branch: "main",
            head_sha: "a".repeat(40),
            status: "completed",
            conclusion: "failure",
            html_url,
          },
        },
      ]
    case "uninstall":
      return ["installation", { ...common, action: "deleted" }]
  }
}

export async function pretendGithub(settings: GithubSettings) {
  const { port, address, website, folder } = settings
  const tokens = new Set<string>()
  const newToken = () => {
    const token = `ghs_${randomBytes(18).toString("hex")}`
    tokens.add(token)
    return token
  }
  const codes = new Set<string>()
  let approve = () => {}

  const install = (url: URL): Answer => {
    const back = (id: number) => {
      const code = randomBytes(12).toString("hex")
      codes.add(code)
      const query = new URLSearchParams({
        installation_id: String(id),
        setup_action: "install",
        code,
        state: url.searchParams.get("state") ?? "",
      })
      return escaped(`${website}/api/github/callback?${query}`)
    }
    const choices = PLACES.map(
      ({ id, account: { login } }) =>
        `<p><a class="go" href="${back(id)}">Install for ${escaped(login)}</a></p>`,
    )
    return page("Install Nessa on GitHub", choices.join(""))
  }

  const first = ({ method, url, headers, body }: Asked): Answer | undefined => {
    const signedIn = tokens.has((headers.authorization ?? "").replace(/^Bearer /, ""))
    const at = `${method} ${url.pathname}`
    if (at === "GET /login/device")
      return page(
        "Connect Nessa to GitHub",
        '<form method="post"><button>Approve this device</button></form>',
      )
    if (at === "POST /login/device") {
      approve()
      return page("Approved", "<p>Go back to Nessa.</p>")
    }
    if (method === "GET" && /^\/apps\/[^/]+\/installations\/new$/.test(url.pathname))
      return install(url)
    if (
      at === "POST /login/oauth/access_token" &&
      headers["content-type"] === "application/json"
    )
      return json(
        200,
        codes.delete(String(objectOf(body).code))
          ? { access_token: newToken(), token_type: "bearer" }
          : { error: "bad_verification_code" },
      )
    if (/^POST \/app\/installations\/\d+\/access_tokens$/.test(at))
      return headers.authorization
        ? json(201, { token: newToken() })
        : json(401, { message: "Bad credentials" })
    if (!signedIn) return undefined
    if (at === "GET /user/installations")
      return json(200, { total_count: PLACES.length, installations: PLACES })
    if (/^GET \/user\/memberships\/orgs\/[^/]+$/.test(at))
      return json(200, { state: "active", role: "admin" })
    if (at === "GET /installation/repositories")
      return json(200, {
        total_count: 1,
        repositories: [
          { id: FAKE_REPO.id, full_name: FAKE_REPO.fullName, private: false },
        ],
      })
    return undefined
  }

  const github = await startFakeGithub({ port, address, first })
  approve = github.approve

  return {
    app: github.appFile,
    commented: github.commented,
    close: github.close,
    website: {
      NESSA_GITHUB_WEB_URL: address,
      NESSA_GITHUB_API_URL: address,
      GITHUB_APP_ID: "4242",
      GITHUB_APP_SLUG: github.slug,
      GITHUB_APP_CLIENT_ID: CLIENT_ID,
      GITHUB_APP_CLIENT_SECRET: CLIENT_SECRET,
      GITHUB_APP_PRIVATE_KEY: keyIn(folder),
      GITHUB_APP_WEBHOOK_SECRET: WEBHOOK_SECRET,
      GITHUB_APP_STATE_SECRET: "local-github-state-secret",
    },
    async sends(kind: GithubEvent): Promise<{ status: number; answer: string }> {
      const [name, event] = eventOf(kind)
      const body = JSON.stringify(event)
      const signed = createHmac("sha256", WEBHOOK_SECRET).update(body).digest("hex")
      const response = await fetch(`${website}/api/github/webhook`, {
        method: "POST",
        headers: {
          "content-type": "application/json",
          "x-github-event": name,
          "x-github-delivery": randomUUID(),
          "x-hub-signature-256": `sha256=${signed}`,
        },
        body,
        signal: AbortSignal.timeout(20_000),
      })
      return { status: response.status, answer: await response.text() }
    },
  }
}
