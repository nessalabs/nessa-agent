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
