/**
 * The fake GitHub answers the device flow as GitHub documents it: pending
 * until approved, the token once, and the account only for that token.
 */
import { strict as assert } from "node:assert"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"

import { FAKE_ACCOUNT, FAKE_REPOSITORY, startFakeGithub } from "./fake-github.mjs"

test("a code is pending until approved, then gives its token once, and the token reads the account", async (t) => {
  const github = await startFakeGithub()
  t.after(() => github.close())
  const dir = mkdtempSync(join(tmpdir(), "fake-github-"))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const app = JSON.parse(readFileSync(github.app(join(dir, "app.json")), "utf8"))
  const post = async (path, fields) =>
    (
      await fetch(`${app.webUrl}${path}`, {
        method: "POST",
        headers: { accept: "application/json" },
        body: new URLSearchParams(fields),
      })
    ).json()
  const refused = await post("/login/device/code", { client_id: "someone-else" })
  assert.equal(refused.error, "unauthorized_client")
  const code = await post("/login/device/code", { client_id: app.clientId })
  assert.match(code.user_code, /^[A-Z]{4}-[A-Z]{4}$/)
  assert.equal(code.user_code, github.userCode())
  assert.equal(code.verification_uri, github.verificationUri)
  const poll = () =>
    post("/login/oauth/access_token", {
      client_id: app.clientId,
      device_code: code.device_code,
      grant_type: "urn:ietf:params:oauth:grant-type:device_code",
    })
  assert.equal((await poll()).error, "authorization_pending")
  github.approve()
  assert.equal((await poll()).access_token, github.token)
  assert.equal((await poll()).error, "incorrect_device_code", "a code is used once")
  const user = (token) =>
    fetch(`${app.apiUrl}/user`, { headers: { authorization: `Bearer ${token}` } })
  assert.deepEqual(await (await user(github.token)).json(), FAKE_ACCOUNT)
  assert.equal((await user("ghu_other")).status, 401)
})

test("the repository's issues are read by id, oldest created first, from since, and an edit keeps its place", async (t) => {
  const github = await startFakeGithub()
  t.after(() => github.close())
  const dir = mkdtempSync(join(tmpdir(), "fake-github-"))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const app = JSON.parse(readFileSync(github.app(join(dir, "app.json")), "utf8"))
  const get = async (path) =>
    (
      await fetch(`${app.apiUrl}${path}`, {
        headers: { authorization: `Bearer ${github.token}` },
      })
    ).json()
  const named = await get("/repos/nessalabs/nessa-agent")
  assert.deepEqual(named, { id: FAKE_REPOSITORY.id, full_name: FAKE_REPOSITORY.fullName })
  assert.deepEqual(await get(`/repositories/${FAKE_REPOSITORY.id}`), named)
  const list = (query) => get(`/repositories/${FAKE_REPOSITORY.id}/issues?${query}`)
  const all = await list("state=all&sort=created&direction=asc&per_page=50&page=1")
  assert.deepEqual(
    all.map((issue) => issue.number),
    [1, 2, 3],
  )
  assert.ok(all[2].pull_request, "a pull request is listed among the issues")
  github.editIssue(1, { title: "Export works again" })
  const since = all[2].updated_at
  const changed = await list(`per_page=50&page=1&since=${since}`)
  assert.deepEqual(
    changed.map((issue) => issue.number),
    [1, 3],
    "since is inclusive, and the edited issue keeps its place by creation",
  )
  const edited = await get(`/repositories/${FAKE_REPOSITORY.id}/issues/1`)
  assert.equal(edited.title, "Export works again")
  assert.ok(
    Date.parse(edited.updated_at) >= Date.now() - 5_000,
    `an edit is stamped now, not ${edited.updated_at}`,
  )
  const missing = await fetch(
    `${app.apiUrl}/repositories/${FAKE_REPOSITORY.id}/issues/99`,
    {
      headers: { authorization: `Bearer ${github.token}` },
    },
  )
  assert.equal(missing.status, 404)
})

test("answers carry GitHub's clock and rate limit, and an unchanged answer is a 304 for its ETag", async (t) => {
  const github = await startFakeGithub({ clockBehindSeconds: 600 })
  t.after(() => github.close())
  const dir = mkdtempSync(join(tmpdir(), "fake-github-"))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const app = JSON.parse(readFileSync(github.app(join(dir, "app.json")), "utf8"))
  const get = (path, headers = {}) =>
    fetch(`${app.apiUrl}${path}`, {
      headers: { authorization: `Bearer ${github.token}`, ...headers },
    })
  const first = await get(`/repositories/${FAKE_REPOSITORY.id}`)
  const behind = Date.now() / 1000 - Date.parse(first.headers.get("date")) / 1000
  assert.ok(behind >= 599 && behind <= 602, `GitHub's clock is ${behind}s behind`)
  assert.equal(first.headers.get("x-ratelimit-remaining"), "4999")
  const etag = first.headers.get("etag")
  assert.match(etag, /^"[0-9a-f]{32}"$/)
  const again = await get(`/repositories/${FAKE_REPOSITORY.id}`, {
    "if-none-match": etag,
  })
  assert.equal(again.status, 304)
  assert.equal(github.calls.notModified, 1)
  const other = await get(`/repositories/${FAKE_REPOSITORY.id}`, {
    "if-none-match": '"x"',
  })
  assert.equal(other.status, 200)
  github.editIssue(1, { title: "Edited" })
  const edited = await (await get(`/repositories/${FAKE_REPOSITORY.id}/issues/1`)).json()
  const stamped = Date.parse(edited.updated_at) / 1000
  assert.ok(Date.now() / 1000 - stamped >= 599, "an edit is stamped on GitHub's clock")
})

test("an App made from a manifest reads its installations only with a JWT signed by its own key", async (t) => {
  const { createPrivateKey, generateKeyPairSync, sign } = await import("node:crypto")
  const github = await startFakeGithub()
  t.after(() => github.close())
  const base = new URL(github.installUrl).origin
  const form = (path, fields) =>
    fetch(`${base}${path}`, {
      method: "POST",
      body: new URLSearchParams(fields),
      redirect: "manual",
    })
  const manifest = {
    name: "Nessa team",
    redirect_url: "http://gateway.test/cb",
    public: false,
  }
  const page = await (
    await form("/organizations/acme/settings/apps/new?state=n1", {
      manifest: JSON.stringify(manifest),
    })
  ).text()
  const code = /name=code value="([^"]+)"/.exec(page)[1]
  assert.equal(
    (await fetch(`${base}/app-manifests/${code}/conversions`, { method: "POST" })).status,
    404,
  )
  const back = new URL(
    (await form("/settings/apps/create", { code })).headers.get("location"),
  )
  assert.equal(back.searchParams.get("state"), "n1")
  assert.equal(back.searchParams.get("code"), code)
  const converted = await fetch(`${base}/app-manifests/${code}/conversions`, {
    method: "POST",
  })
  assert.equal(converted.status, 201)
  const app = await converted.json()
  assert.equal(app.owner.login, "acme")
  assert.match(app.pem, /^-----BEGIN RSA PRIVATE KEY-----/)
  assert.equal(
    (await fetch(`${base}/app-manifests/${code}/conversions`, { method: "POST" })).status,
    404,
  )
  const installation = github.install("acme")
  const jwt = (key, iss = String(app.id)) => {
    const now = Math.floor(Date.now() / 1000)
    const part = (value) => Buffer.from(JSON.stringify(value)).toString("base64url")
    const signed = `${part({ alg: "RS256", typ: "JWT" })}.${part({ iat: now - 60, exp: now + 540, iss })}`
    return `${signed}.${sign("sha256", Buffer.from(signed), key).toString("base64url")}`
  }
  const call = (token, path, method = "GET") =>
    fetch(`${base}/app/installations/${path}`, {
      method,
      headers: { authorization: `Bearer ${token}` },
    })
  const own = createPrivateKey(app.pem)
  const read = await call(jwt(own), installation)
  assert.equal(read.status, 200)
  assert.deepEqual(await read.json(), {
    id: installation,
    app_id: app.id,
    account: { login: "acme" },
  })
  assert.equal((await call(jwt(own), 1)).status, 404)
  const other = generateKeyPairSync("rsa", { modulusLength: 2048 }).privateKey
  assert.equal((await call(jwt(other), installation)).status, 401)
  const minted = await call(jwt(own), `${installation}/access_tokens`, "POST")
  assert.equal(minted.status, 201)
  assert.match((await minted.json()).token, /^ghs_/)
  github.appOutage(true)
  assert.equal((await call(jwt(own), installation)).status, 503)
  assert.deepEqual(github.appCalls, {
    conversions: 3,
    installation: 1,
    tokens: 1,
    refused: 1,
  })
})
