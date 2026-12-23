import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type {
  Action,
  CheckContext,
  Invariant,
  PersonClient,
  RecordSnapshot,
} from "../../src/api.ts"
import { gateway, mock, modelRun, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, readText, revise, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { VAULT_PASSWORD, signInToPages } from "../pages/share-box.ts"
import {
  type BuiltPage,
  builtIn,
  builtPageRecords,
  editsIn,
  keepBuilt,
  STANDING_AT_REST,
  type StandingAtRest,
  WENT_LIVE,
  type WentLive,
  withEdits,
} from "../records/built-pages.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { everyVersion, sameAsk } from "../../src/client-steps.ts"

const FILE = "trip.html"
const OTHERS = ["Maya", "Sam"] as const
const SAID_AGAIN = new Set(["publish_unconfirmed", "nessa_cloud_upstream_unavailable"])

type Building = BuiltPage & { readonly chat: string; readonly artifactId: string }

const directoryOf = ({ world }: CheckContext): string => {
  assert.ok(world.gateway, "building together needs a gateway")
  return world.gateway.directory
}

async function unlocked({ people, abort }: CheckContext): Promise<PersonClient> {
  const client = await people.owner.client()
  const { state } = await waitFor(
    () => client.calls.account.getVaultStatus().catch(() => undefined),
    (status) => status !== undefined,
    abort,
    "the gateway to answer",
  ).then((status) => status ?? assert.fail("the vault answered nothing"))
  if (state === "locked")
    await client.calls.account.unlockVault({ passphrase: VAULT_PASSWORD })
  await waitFor(
    () => client.calls.cloud.getStatus(),
    (status) => status.state === "connected",
    abort,
    "the gateway to be signed in again",
  )
  return people.owner.app()
}

async function begin(context: CheckContext): Promise<Building> {
  const { world, people, abort } = context
  const cloud = await startPagesCloud(() => world.clock.wallNow())
  abort.addEventListener("abort", () => void cloud.close(), { once: true })
  await world.server.restart({
    env: { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) },
  })
  await signInToPages(await people.owner.client(), abort)
  const owner = await people.owner.app()
  const chat = await openChat(owner)
  await runTurn(
    owner,
    world.agent("codex"),
    chat,
    "make the trip page",
    [writeFile(FILE, withEdits(["first"])), publish(FILE)],
    "made",
    abort,
  )
  const [made] = await artifactsNamed(owner, chat, FILE)
  assert.ok(made, "the chat keeps the page's artifact")
  const { artifactId } = made
  await owner.calls.cloud.publishPage(
    {
      artifactId,
      version: 1,
      first: {
        access: "public",
        name: "trip",
        options: { copies: false, searchable: false },
        together: false,
      },
    },
    { requestId: randomUUID() },
  )
  const [page] = cloud.pages()
  assert.ok(page, "the first release makes the page")
  const building = { cloud, page: page.page, chat, artifactId }
  keepBuilt(directoryOf(context), building)
  return building
}

async function building(
  context: CheckContext,
): Promise<{ readonly client: PersonClient; readonly here: Building }> {
  const here = builtIn(directoryOf(context)) ?? (await begin(context))
  return { client: await unlocked(context), here: here as Building }
}

const codeOf = (error: unknown): string =>
  (error as { code?: string }).code ?? String(error)

async function asked<Out>(
  ask: () => Promise<Out>,
  refusals: readonly string[],
): Promise<Out | undefined> {
  for (let tries = 0; ; tries += 1) {
    try {
      return await ask()
    } catch (error) {
      const code = codeOf(error)
      if (refusals.includes(code)) return undefined
      if (tries === 4 || !SAID_AGAIN.has(code)) throw error
    }
  }
}

async function editsOfVersion(
  client: PersonClient,
  { chat, artifactId }: Building,
  wanted: number,
): Promise<readonly string[]> {
  const { versions } = await everyVersion(client, {
    conversationId: chat,
    artifactId,
  })
  const found = versions.find(({ version }) => version === wanted)
  assert.ok(found, `version ${wanted} is kept`)
  const { digest, mimeType, size } = found
  const bytes = await client.files.read({ conversationId: chat, digest, mimeType, size })
  return editsIn(await bytes.text())
}

const save = (
  client: PersonClient,
  { chat, artifactId }: Building,
  over: number,
  edits: readonly string[],
) => revise(client, chat, artifactId, over, withEdits(edits), randomUUID(), "text/html")

const editHere: Action = {
  name: "edit-here",
  async run(context, random) {
    const { client, here } = await building(context)
    const { chat, page } = here
    const { newest, merging } = await client.calls.cloud.getPageStanding({ pageId: page })
    const now = editsIn(await readText(client, chat, FILE))
    const before =
      merging === undefined ? [] : await editsOfVersion(client, here, merging)
    const mine = `here-${random.int(1_000_000)}`
    assert.ok(newest, "the page is built from the artifact here")
    await save(client, here, newest, [...before, ...now, mine])
  },
}

const publishHere: Action = {
  name: "publish-here",
  async run(context, random) {
    const { client, here } = await building(context)
    const { cloud, page, artifactId } = here
    const { hasLive, newest } = await client.calls.cloud.getPageStanding({ pageId: page })
    const read = await client.calls.cloud.getPage({ pageId: page })
    assert.ok(newest, "the page is built from the artifact here")
    const raced = random.next() < 0.3
    if (raced)
      cloud.publishAs(random.pick(OTHERS), page, onTop(here, random.int(1_000_000)))
    if (random.next() < 0.3) cloud.loseNextSwitchAnswer()
    const params = {
      requestId: randomUUID(),
      artifactId,
      version: newest,
      pageId: page,
      expectedChange: read.page.summary.change,
    }
    const live = await asked(
      () => client.calls.cloud.publishPage(...sameAsk(params)),
      ["stale_change"],
    )
    assert.equal(
      live !== undefined,
      hasLive && !raced,
      "a version goes live exactly when it has the live one in it",
    )
  },
}

const onTop = ({ cloud, page }: Building, edit: number): string =>
  withEdits([...editsIn(cloud.served(page, "index.html") ?? ""), `theirs-${edit}`])

const somebodyPublishes: Action = {
  name: "somebody-publishes",
  async run(context, random) {
    const { here } = await building(context)
    here.cloud.publishAs(
      random.pick(OTHERS),
      here.page,
      onTop(here, random.int(1_000_000)),
    )
  },
}

async function takeLiveIn(context: CheckContext): Promise<void> {
  const { client, here } = await building(context)
  const { newest } = await client.calls.cloud.getPageStanding({ pageId: here.page })
  assert.ok(newest, "the page is built from the artifact here")
  const params = {
    requestId: randomUUID(),
    pageId: here.page,
    access: "public" as const,
    over: newest,
  }
  const taken = await asked(
    () => client.calls.cloud.createPageArtifact(...sameAsk(params)),
    [],
  )
  assert.equal(taken?.artifactId, here.artifactId, "one page has one artifact here")
  const again = await asked(
    () => client.calls.cloud.createPageArtifact(...sameAsk(params)),
    [],
  )
  assert.deepEqual(again, taken, "the same request takes it in once")
}

const takeIn: Action = { name: "take-in", run: takeLiveIn }

async function putDraftLive(
  client: PersonClient,
  { cloud, page: pageId }: Building,
  random: { next(): number },
): Promise<void> {
  const { page } = await client.calls.cloud.getPage({ pageId })
  assert.ok(page.draft, "the page has a draft")
  const params = {
    requestId: randomUUID(),
    pageId,
    expectedChange: page.summary.change,
    release: page.draft.release,
    fromDraft: true,
  }
  const closed = random.next() < 0.4
  if (closed) cloud.closeDraftBeforeNextSwitch()
  else if (random.next() < 0.3) cloud.loseNextSwitchAnswer()
  const before = cloud.wentLive(pageId).length
  const live = await asked(
    () => client.calls.cloud.restorePageRelease(...sameAsk(params)),
    ["stale_change"],
  )
  assert.equal(live !== undefined, !closed, "a closed draft does not go live")
  const now = cloud.wentLive(pageId).length
  assert.equal(now, before + (closed ? 0 : 1), "a draft goes live once, or not at all")
}

const tryOut: Action = {
  name: "try-out",
  async run(context, random) {
    const { client, here } = await building(context)
    const { newest, hasLive } = await client.calls.cloud.getPageStanding({
      pageId: here.page,
    })
    const { page } = await client.calls.cloud.getPage({ pageId: here.page })
    assert.ok(newest, "the page is built from the artifact here")
    const { draft } = page
    if (draft?.hasLive === true) return putDraftLive(client, here, random)
    const params = {
      requestId: randomUUID(),
      pageId: here.page,
      artifactId: here.artifactId,
      version: newest,
      ...(draft === undefined ? {} : { replaces: draft.release }),
    }
    const tried = await asked(
      () => client.calls.cloud.publishPageDraft(...sameAsk(params)),
      [],
    )
    assert.equal(tried?.page.draft?.hasLive, hasLive, "a draft says what its version has")
    if (hasLive && random.next() < 0.5) await putDraftLive(client, here, random)
  },
}

const copyIntoFolder: Action = {
  name: "copy-into-a-folder",
  async run(context, random) {
    const { client, here } = await building(context)
    const { cloud, page } = here
    const url = cloud.pages().find((each) => each.page === page)?.url
    assert.ok(url, "the page has a link")
    cloud.allowCopies(page)
    const name = `Trips ${random.int(1_000_000)}`
    const { folder } = await client.calls.artifacts.createFolder(
      { name, place: {} },
      { requestId: randomUUID() },
    )
    const { folderId } = folder
    const params = { requestId: randomUUID(), url, place: { folderId } }
    const deleteFolder = () =>
      client.calls.artifacts.deleteFolder({ folderId }, { requestId: randomUUID() })
    const gone = random.next() < 0.4
    if (gone) await deleteFolder()
    const copy = await asked(
      () => client.calls.cloud.copyPage(...sameAsk(params)),
      ["folder_not_found"],
    )
    assert.equal(copy === undefined, gone, "a copy goes into a folder that is there")
    if (copy === undefined) return
    const { rows } = await client.calls.artifacts.list({ folderId, sort: "newest" })
    assert.deepEqual(
      rows.map(({ artifactId }) => artifactId),
      [copy.artifactId],
      "the folder holds the copy and nothing else",
    )
    if (random.next() < 0.5) await deleteFolder()
    const again = await asked(() => client.calls.cloud.copyPage(...sameAsk(params)), [])
    assert.deepEqual(again, copy, "the same request makes one copy")
  },
}

async function atRest(context: CheckContext): Promise<void> {
  const { client, here } = await building(context)
  const before = await client.calls.cloud.getPageStanding({ pageId: here.page })
  assert.ok(before.newest, "the page is built from the artifact here")
  await save(client, here, before.newest, ["last"])
  await takeLiveIn(context)
  const standing = await client.calls.cloud.getPageStanding({ pageId: here.page })
  const offered = [standing.newest, standing.merging].filter((each) => each !== undefined)
  const edits = await Promise.all(
    offered.map((version) => editsOfVersion(client, here, version)),
  )
  here.standing = {
    mineIsOffered: edits.flat().includes("last"),
    liveIsMine: standing.live?.personId === standing.you,
    hasLive: standing.hasLive,
  }
  await here.cloud.close()
}

const lives = (snapshot: RecordSnapshot): readonly WentLive[] =>
  (snapshot[WENT_LIVE] ?? []).map((row) => row.value as WentLive)

const nobodyIsOverwritten: Invariant = {
  name: "nobody-is-overwritten",
  rule: "PAGEBUILD-005",
  records: [WENT_LIVE],
  faults: ["restart"],
  control: {
    name: "a release goes live without what was live before it",
    plant: (snapshot) => ({
      ...snapshot,
      [WENT_LIVE]: [
        ...(snapshot[WENT_LIVE] ?? []),
        { record: WENT_LIVE, key: [1_000_000], value: { edits: ["mine-only"] } },
      ],
    }),
  },
  check(snapshot) {
    let before: readonly string[] = []
    for (const [at, { edits }] of lives(snapshot).entries()) {
      const lost = before.find((edit) => !edits.includes(edit))
      if (lost !== undefined)
        return { holds: false, why: `release ${at + 1} went live without ${lost}` }
      before = edits
    }
    return { holds: true }
  },
}

const whatIsLiveIsHere: Invariant = {
  name: "what-was-taken-in-is-here",
  rule: "PAGEBUILD-009",
  records: [STANDING_AT_REST],
  faults: ["restart"],
  control: {
    name: "the live version is not in the artifact after it was taken in",
    plant: (snapshot) => ({
      ...snapshot,
      [STANDING_AT_REST]: (snapshot[STANDING_AT_REST] ?? []).map((row) => ({
        ...row,
        value: { ...(row.value as StandingAtRest), hasLive: false },
      })),
    }),
  },
  check(snapshot) {
    for (const row of snapshot[STANDING_AT_REST] ?? [])
      if (!(row.value as StandingAtRest).hasLive)
        return { holds: false, why: "the live version was taken in and is not here" }
    return { holds: true }
  },
}

const ownWorkIsOffered: Invariant = {
  name: "own-unpublished-work-is-still-offered",
  rule: "PAGEBUILD-003",
  records: [STANDING_AT_REST],
  faults: ["restart"],
  control: {
    name: "taking the live version in hides what was not published yet",
    plant: (snapshot) => ({
      ...snapshot,
      [STANDING_AT_REST]: (snapshot[STANDING_AT_REST] ?? []).map((row) => ({
        ...row,
        value: { ...(row.value as StandingAtRest), mineIsOffered: false },
      })),
    }),
  },
  check(snapshot) {
    for (const row of snapshot[STANDING_AT_REST] ?? [])
      if (!(row.value as StandingAtRest).mineIsOffered)
        return { holds: false, why: "an unpublished edit is no longer offered" }
    return { holds: true }
  },
}

export default modelRun({
  name: "builders-publish-in-any-order",
  rules: ["PAGEBUILD-003", "PAGEBUILD-005", "PAGEBUILD-009"],
  needs: ["world.local", "records.read", "agent.mock", "artifact.versions"],
  world: {
    gateway: gateway.local(),
    records: [builtPageRecords],
    agents: { codex: mock.codex() },
  },
  actions: [editHere, publishHere, somebodyPublishes, takeIn, tryOut, copyIntoFolder],
  invariants: [nobodyIsOverwritten],
  atEnd: [whatIsLiveIsHere, ownWorkIsOffered],
  settle: atRest,
  envelope: { faults: ["restart"] },
  steps: 40,
})
