import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { appWorld, installedApp, openPagePlugin } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { openLibrary } from "../pages/library.ts"

const PLAN = "plan.md"
const FIRST = "# Plan\n\nShip on Monday.\n"
const REWRITTEN = `# Plan\n\nShip on Friday.\n\n${"One more line of the plan.\n".repeat(1500)}`

const html = `<!doctype html><html><body>
<button id="read">Read</button><button id="rewrite">Rewrite</button><button id="comment">Comment</button><output id="said"></output>
<script>
const { artifacts, sessions, files } = nessa.client
const say = (text) => { document.getElementById("said").textContent = text }
const press = (id, act) => {
  document.getElementById(id).onclick = () => { say("working"); act().then(say, (cause) => say("refused " + nessa.refusal(cause))) }
}
const plan = async () => (await artifacts.list({ sort: "newest" })).items.find((row) => row.name === ${JSON.stringify(PLAN)})
press("read", async () => {
  const found = await plan()
  if (!found) return "no plan"
  return "read " + (await (await files.read({ sessionId: found.sessionId, digest: found.digest, mediaType: found.mediaType, size: found.size })).text()).split("\\n")[2]
})
press("rewrite", async () => {
  const { sessionId, artifactId, version } = await plan()
  const bytes = new Blob([${JSON.stringify(REWRITTEN)}])
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", await bytes.arrayBuffer()))
  const digest = "sha256:" + Array.from(hash, (byte) => byte.toString(16).padStart(2, "0")).join("")
  const mediaType = "text/markdown"
  const begun = await sessions.beginAttachmentUpload({ sessionId, digest, mediaType, size: bytes.size })
  const upload = begun.state === "stored" ? begun : await files.upload({ ticket: begun.ticket, mediaType, bytes })
  const kept = await artifacts.addVersion({ sessionId, artifactId, ifVersion: version, upload: { digest: upload.digest, size: upload.size }, replace: false })
  return "version " + kept.version
})
press("comment", async () => {
  const { sessionId, artifactId, version } = await plan()
  await artifacts.addComment({ sessionId, artifactId, version, text: "Moved to Friday." })
  return "commented"
})
</script></body></html>`

export default story(
  {
    rule: "APPRIGHT-009",
    scenario: "page-works-with-artifacts",
    needs: ["world.local", "world.window.chromium", "world.window.host", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { app: maker } = await installedApp(world, owner, "maker", ["artifacts.change"])
    const { app: other } = await installedApp(world, owner, "other", ["artifacts.change"])
    const project = (await owner.plugins.list()).items.find(
      ({ pluginId: appId }) => appId === "maker",
    )?.setup?.projectId
    assert.ok(project, "setup made the maker's project")
    const file = { name: PLAN, mediaType: "text/markdown" as const, content: FIRST }
    const saved = await maker.artifacts.create(
      { ...file, projectId: project },
      { requestId: randomUUID() },
    )
    const { sessionId: conversationId, artifactId } = saved
    assert.equal(
      await refusal(other.artifacts.get({ sessionId: conversationId, artifactId })),
      "session_not_found",
      "APPRIGHT-008: a plugin with its own reach finds no other project's artifact",
    )
    assert.equal(
      await refusal(
        other.artifacts.create(
          { ...file, projectId: project },
          { requestId: randomUUID() },
        ),
      ),
      "not_allowed",
      "APPRIGHT-010: and saves nothing there",
    )
    maker.close()
    other.close()

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    const app = await openPagePlugin(owner, page, {
      appId: "editor",
      title: "Editor",
      html,
      rights: ["artifacts.change.everywhere", "records.read"],
    })
    const press = async (name: string, wanted: RegExp, what: string) => {
      await app.getByRole("button", { name, exact: true }).click()
      await waitFor(
        () => app.locator("#said").textContent(),
        (text) => wanted.test(text ?? ""),
        abort,
        what,
      )
    }
    await press(
      "Read",
      /^read Ship on Monday\.$/,
      "APPRIGHT-008: the page reads the plan",
    )
    await press(
      "Rewrite",
      /^version 2$/,
      "PAGECLIENT-007: the page uploads a new version",
    )
    await press(
      "Read",
      /^read Ship on Friday\.$/,
      "APPRIGHT-009: the new version is read",
    )
    await press("Comment", /^commented$/, "APPRIGHT-009: the page comments on the plan")

    const { artifact } = await owner.artifacts.get({
      sessionId: conversationId,
      artifactId,
    })
    const person = owner.productSession.principalId
    assert.deepEqual(artifact.source, { kind: "plugin", plugin: "editor" })
    assert.deepEqual([artifact.actor.kind, artifact.actor.person], ["person", person])
    assert.equal(artifact.size, Buffer.byteLength(REWRITTEN))
    const { items: comments } = await owner.artifacts.listComments({
      sessionId: conversationId,
      artifactId,
    })
    assert.deepEqual(
      comments.map(({ text, author }) => [text, author.person, author.plugin]),
      [["Moved to Friday.", person, "editor"]],
      "APPRIGHT-009 named-with-its-person: the comment names the plugin",
    )

    await owner.plugins.setPermission(
      { pluginId: "editor", permission: "artifacts.change.everywhere", on: false },
      { requestId: randomUUID() },
    )
    await press("Read", /^refused /, "APPRIGHT-008: turned off, it reads nothing")
    await press("Read", /^refused not_allowed$/, "APPRIGHT-008: signed in again, neither")

    await openLibrary(page)
    await page.locator(`[data-library-card="${PLAN}"] .library-card-open`).click()
    await page.locator("[data-artifact-view]").getByText("Ship on Friday.").waitFor()
    assert.deepEqual(opened.errors(), [])
  },
)
