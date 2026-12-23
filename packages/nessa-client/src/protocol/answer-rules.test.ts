import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { ProductMethods } from "../generated/product-methods.js"
import { channelRules } from "../generated/product.js"
import { answerRules, checkedAnswer } from "./answer-rules.js"
import { NessaAnswerShapeError } from "./product-shape.js"

const chat = "c0000000-0000-4000-8000-000000000000"
const other = "d0000000-0000-4000-8000-000000000000"
const digest = "a".repeat(64)

type Parts = Readonly<Record<string, unknown>>
const without = (parts: Parts): Parts =>
  Object.fromEntries(Object.entries(parts).filter(([, value]) => value !== undefined))

type Broken = Readonly<Record<string, Parts>>
type Case = readonly [
  method: keyof ProductMethods,
  sent: Parts,
  answer: Parts,
  broken: Broken,
]

const credential = {
  id: "b",
  principalId: "p",
  organizationId: "org",
  audienceId: "aud",
  issuedAt: 5,
  expiresAt: 6,
  revokedAt: null,
  grants: [{ action: "read", resource: { organizationId: "org", id: "r" } }],
}
const strangersGrant = {
  ...credential,
  grants: [{ action: "read", resource: { organizationId: "else", id: "r" } }],
}
const machine = {
  hostname: "h",
  os: "o",
  osVersion: "1",
  arch: "arm64",
  cpus: 1,
  cpuPermille: 1,
  memoryTotalBytes: 2,
  memoryUsedBytes: 1,
  diskTotalBytes: 2,
  diskUsedBytes: 1,
  disks: [{ mount: "/", totalBytes: 2, usedBytes: 1 }],
}
const boat = { state: "connected", environment: "e", image: "i", via: "signIn" }
const box = {
  boxId: "box",
  name: "Box",
  cloud: "boat",
  machine: "vm",
  url: "wss://box",
  state: "running",
  mayRun: true,
  extraMachines: [],
  lostItsLabel: false,
  onAnotherAccount: false,
  createdAtMs: 1,
  updatedAtMs: 2,
}
const account = { userId: "u", tier: "free", expiresAt: 1 }
const hook = {
  hookId: chat,
  label: "l",
  provider: "custom",
  conversationId: chat,
  url: "https://hooks.example/h",
  createdAt: 1,
  deliveredCount: 0,
}
const tunnel = {
  enabled: true,
  mode: "quick",
  hasToken: false,
  ingress: "i",
  status: "ready",
  address: "wss://a",
}
const remote = {
  id: "r",
  sshAlias: "host",
  gatewayId: "gateway",
  buildVersion: "1",
  localPort: 1,
  addedAt: 1,
}
const twin = (box: string) => ({ box, channel: "ch_aaaaaaaaaa" })
const place = { version: 1, homeBox: chat, twins: [twin(chat), twin(other)] }
const channel = {
  owner: { kind: "person", id: "p" },
  channelId: "default",
  name: "n",
  folder: "/f",
  folderMade: true,
  agent: null,
  model: null,
  approvalMode: "ask",
  notes: "",
  createdAtMs: 1,
  coordinatorConversationId: null,
  coordinatorOn: false,
  place,
  twinOf: null,
}
const plain = { mode: "plain" }
const styles = { nessa: {}, effective: { coordinator: plain, thread: plain } }
const app = {
  appId: "app",
  packageVersion: "1",
  digest,
  views: [],
  commands: [],
  conversations: 1,
  running: 0,
}
const halfCounted = { ...app, running: undefined }
const review = {
  appId: "app",
  packageVersion: "1",
  entrypoint: "index.html",
  assetCount: 1,
  digest,
  requestedCapabilities: [],
  desktop: [],
  trust: "local",
  views: [],
}
const transfer = { transferId: chat, size: 1, digest }
const page = { uri: "ui://a/b", html: "<p>", inputJson: "{}" }
const github = { state: "signed_out", installUrl: "https://github.example" }
const terminal = {
  terminalId: `t_${"0".repeat(32)}`,
  title: "t",
  kind: "shell",
  requestId: "the-opener",
  folder: "/",
  shell: "sh",
  runsOn: "here",
  startedAtMs: 1,
  state: "running",
  programStatus: { state: "blocked", kind: "question", progress: 1, updatedAtMs: 1 },
}
const program = (parts: Parts) => ({
  ...terminal,
  programStatus: { state: "idle", updatedAtMs: 1, ...parts },
})
const scope = {
  receiver: "r",
  origin: "o",
  stream: chat,
  incarnation: "i",
  schema: "s",
  accessEpoch: "1",
}
const session = {
  version: 1,
  gatewayId: "gateway",
  buildVersion: "1",
  principalId: "p",
  organizationId: "org",
  membershipId: "m",
  credentialId: "c",
  audienceId: "gateway",
  expiresAt: null,
  complete: true,
  grants: credential.grants,
  methods: ["server.health"],
}
const bytes = (count: number) => Array.from({ length: count }, () => 0)
const enrollment = {
  invitationId: bytes(16),
  consentId: bytes(16),
  generation: 1,
  class: "peer-gateway-conversation-read",
  samePerson: true,
  grant: credential.grants[0],
  createdAtMs: 1,
  expiresAtMs: 2,
  phase: "available",
  cleanupPending: false,
}
const samePhone = { ...enrollment, class: "phone" }
const epoch = "e".repeat(32)
const agent = {
  name: "claude",
  kind: "compiled",
  displayName: "Claude",
  needsSignIn: true,
  accountKinds: ["default"],
  credential: "native",
  nativeHooks: true,
  hasMock: true,
  ownSignIn: true,
  terminalSignIn: "sign in",
  usageLimits: true,
  offeredAtSetup: true,
  catalogProvider: "anthropic",
  modelMaker: "anthropic",
  runsTeamProfiles: true,
  mark: "claude",
  signInArt: "claude",
  terminalApps: [],
  enabled: true,
}
const generation = { agent: "claude", generation: 1 }
const projectRule = {
  id: "rule",
  projectId: "default",
  text: "t",
  state: "confirmed",
  rev: 1,
  source: { kind: "manual", label: "l" },
  updatedAtMs: 1,
}
const askId = "a".repeat(32)
const ask = {
  askId,
  question: "q",
  choices: [
    { label: "a", consequence: "c" },
    { label: "b", consequence: "c" },
  ],
  recommended: 0,
  reason: "r",
  askedAtMs: 1,
}
const outOfReach = { ...ask, recommended: 3 }
const logged = {
  askId,
  projectId: "default",
  ask,
  againstRecommendation: false,
  changes: [],
  askedAtMs: 1,
}
const helperNote = { id: "note", text: "t", source: "s" }
const server = {
  kind: "stdio",
  name: "s",
  command: "c",
  args: [],
  envNames: [],
  enabled: true,
  managed: false,
}
const review3 = { offset: 3, totalBytes: 4, data: "AA==" }
const signInUrl = "https://sign.example"

const cases: readonly Case[] = [
  [
    "apps.revokeCredentials",
    { appId: "app", requestId: "r" },
    { appId: "app", requestId: "r", revoked: 1 },
    { "is another app": { appId: "other" } },
  ],
  [
    "artifact.read",
    { offset: 3, maxBytes: 9, size: 4 },
    { offset: 3, data: "AA==" },
    { "is another range": { offset: 0 }, "is short": { data: "" } },
  ],
  [
    "attachment.begin",
    { requestId: "r" },
    {
      requestId: "r",
      state: "upload_required",
      ticket: "a".repeat(64),
      expiresAtMs: 1,
      digest: null,
      mimeType: null,
      size: null,
    },
    {
      "owes an upload without a ticket": { ticket: null },
      "owes an upload of stored bytes": { size: 1 },
    },
  ],
  [
    "issue.children",
    { issue: "iss_1" },
    { issues: [], complete: true },
    { "ends early with no way on": { complete: false } },
  ],
  [
    "issue.setSource",
    { projectId: "default", requestId: "r" },
    {
      projectId: "default",
      source: { kind: "github", repository: "a/b", repositoryId: 1, state: "armed" },
      sync: { state: "idle", sourceVersion: 1 },
    },
    {
      "is a provider still arming": { source: { kind: "provider", state: "pending" } },
    },
  ],
  [
    "server.health",
    {},
    { ok: true, runtimeStatus: "ready", uptimeMs: 1 },
    { "is no health": { uptimeMs: "long" } },
  ],
  [
    "auth.session",
    {},
    session,
    {
      "grants another organization": { grants: strangersGrant.grants },
      "names a method twice": { methods: ["server.health", "server.health"] },
    },
  ],
  [
    "pairing.create",
    {},
    { code: "ABCD-EFGH", status: enrollment },
    { "says the same person of a phone": { status: samePhone } },
  ],
  [
    "pairing.pending",
    {},
    { complete: true, items: [enrollment] },
    { "says the same person of a phone": { items: [samePhone] } },
  ],
  [
    "pairing.approve",
    {},
    { status: enrollment },
    { "says the same person of a phone": { status: samePhone } },
  ],
  [
    "pairing.status",
    {},
    enrollment,
    { "says the same person of a phone": { class: "phone" } },
  ],
  [
    "agents.describe",
    {},
    { agents: [agent], snapshotId: 1, gatewayEpoch: epoch },
    {
      "describes one twice": { agents: [agent, agent] },
      "launches nothing it can name": { agents: [{ ...agent, kind: "standard-acp" }] },
    },
  ],
  [
    "agents.recheckRuntimes",
    {},
    { generations: [generation], gatewayEpoch: epoch },
    { "names one twice": { generations: [generation, generation] } },
  ],
  [
    "agents.setEnabled",
    { agent: "claude" },
    { agent: "claude", enabled: true, snapshotId: 1, gatewayEpoch: epoch },
    { "is another agent": { agent: "codex" } },
  ],
  [
    "agents.setNativeHooks",
    { agent: "claude", requestId: "r" },
    { agent: "claude", enabled: true, requestId: "r" },
    { "is another agent": { agent: "codex" } },
  ],
  [
    "project.rules",
    {},
    { projectId: "default", rules: [projectRule], proposals: [], truncated: false },
    { "lists one twice": { rules: [projectRule, projectRule] } },
  ],
  [
    "decision.showAnyway",
    {},
    { ask },
    { "recommends what it does not offer": { ask: outOfReach } },
  ],
  [
    "decision.log",
    {},
    { rows: [logged] },
    {
      "is about another question": { rows: [{ ...logged, askId: "b".repeat(32) }] },
      "recommends what it does not offer": { rows: [{ ...logged, ask: outOfReach }] },
    },
  ],
  [
    "decision.overview",
    {},
    {
      days: [],
      totals: {
        decided: 0,
        byYou: 0,
        byHelper: 0,
        against: 0,
        sentBack: 0,
        guessed: 0,
        predicted: 0,
        rules: 0,
      },
      projects: [],
      recent: [],
      proposals: [],
      guesses: [],
      helper: {
        defaults: {
          screen: true,
          sendBack: true,
          easyChoices: "you",
          easyAfterSeconds: 60,
          askWhy: true,
          ruleQuestions: true,
        },
        rev: 1,
      },
      notes: [helperNote],
      truncated: false,
      notesTruncated: false,
    },
    { "lists a note twice": { notes: [helperNote, helperNote] } },
  ],
  [
    "mcpServers.list",
    {},
    { complete: true, revision: "1", servers: [server] },
    {
      "runs nothing": { servers: [without({ ...server, command: undefined })] },
      "runs here and elsewhere": { servers: [{ ...server, id: "i", url: "https://u" }] },
    },
  ],
  [
    "mcpServers.inspect",
    {},
    { complete: true, tools: [] },
    { "is cut without a reason": { complete: false } },
  ],
  [
    "conversation.create",
    { conversationId: chat, requestId: "r" },
    { conversationId: chat },
    { "is another chat": { conversationId: other } },
  ],
  [
    "conversation.peek",
    { conversationId: chat },
    { conversationId: chat, executionId: null },
    { "is another chat": { conversationId: other } },
  ],
  [
    "conversation.readEarlier",
    { conversationId: chat },
    {
      conversationId: chat,
      messages: [],
      tools: [],
      handoffs: [],
      more: false,
      truncated: false,
    },
    { "is another chat": { conversationId: other } },
  ],
  [
    "conversation.message",
    { requestId: "r" },
    { requestId: "r", messageId: "m", acceptedAtMs: 1, deliveryState: "pending" },
    { "started without a turn": { deliveryState: "assigned" } },
  ],
  [
    "conversation.messageStatus",
    { requestId: "r" },
    { requestId: "r", found: false },
    { "describes what it did not find": { messageId: "m" } },
  ],
  [
    "conversation.setApprovalMode",
    { requestId: "r", mode: "ask" },
    { requestId: "r", mode: "ask" },
    { "set another mode": { mode: "full" } },
  ],
  [
    "conversation.setUsageLimitAutoContinue",
    { requestId: "r", enabled: true },
    { requestId: "r", enabled: true },
    { "set the opposite": { enabled: false } },
  ],
  [
    "conversation.permissionReview",
    { offset: 3, maxBytes: 9 },
    review3,
    {
      "is another part": { offset: 0 },
      "is shorter than the part": { totalBytes: 5 },
      "starts past the end": { totalBytes: 3 },
    },
  ],
  [
    "conversation.whoami",
    { conversationId: chat },
    {
      conversationId: chat,
      rootConversationId: chat,
      model: "m",
      approvalMode: "ask",
      subagents: [],
      truncated: false,
      ownershipKnown: true,
      guidance: "g",
    },
    { "is another chat": { conversationId: other } },
  ],
  [
    "credential.issue",
    { requestId: "r" },
    { credential, secret: "s" },
    {
      "ends before it starts": { credential: { ...credential, expiresAt: 5 } },
      "grants another organization": { credential: strangersGrant },
    },
  ],
  [
    "credential.list",
    { after: "a" },
    { credentials: [credential], outdated: ["b"], next: "b" },
    {
      "names an outdated credential it does not list": { outdated: ["c"] },
      "goes back": { credentials: [{ ...credential, id: "A" }], next: "A" },
      "continues from another place": { next: "c" },
      "grants another organization": { credentials: [strangersGrant] },
    },
  ],
  [
    "credential.revoke",
    { requestId: "r", credentialId: "b" },
    { credentialId: "b", revision: 1 },
    { "is another credential": { credentialId: "c" } },
  ],
  [
    "devices.list",
    {},
    { hub: machine },
    {
      "uses more memory than there is": { hub: { ...machine, memoryUsedBytes: 3 } },
      "uses more disk than there is": { hub: { ...machine, diskUsedBytes: 3 } },
      "fills one disk past its size": {
        hub: { ...machine, disks: [{ mount: "/", totalBytes: 2, usedBytes: 3 }] },
      },
    },
  ],
  [
    "boat.status",
    {},
    { ...boat, signIn: { state: "waiting", url: signInUrl } },
    {
      "is connected to nothing": { environment: undefined },
      "is disconnected yet has an image": { state: "disconnected" },
      "names a login from a token": { via: "token", login: "me" },
      "opens no web page": { signIn: { state: "waiting", url: "file:///etc" } },
      "failed without a cause": { signIn: { state: "failed" } },
    },
  ],
  [
    "agent37.status",
    {},
    { state: "connected", template: "t" },
    {
      "is connected without a template": { template: undefined },
      "is locked with a template": { state: "locked" },
    },
  ],
  [
    "cloud.boxes.list",
    {},
    {
      boxes: [box, { ...box, state: "asking", machine: undefined, url: undefined }],
      complete: true,
      otherMachines: [{ cloud: "boat", id: "vm-2" }],
      unread: [],
    },
    {
      "names none": { boxes: [{ ...box, name: "" }] },
      "refuses without a reason": { boxes: [{ ...box, state: "refused" }] },
      "gives a reason for nothing": { boxes: [{ ...box, refusedFor: "gone" }] },
    },
  ],
  [
    "cloud.boxes.create",
    { boxId: "box" },
    { cloudBox: box, credential: "c" },
    {
      "gives an empty credential": { credential: "" },
      "gives a box without an address": { cloudBox: { ...box, url: undefined } },
      "gives a box that is not made": { cloudBox: { ...box, state: "setting_up" } },
    },
  ],
  [
    "cloud.boxes.wake",
    { boxId: "box" },
    { boxId: "box", url: "u" },
    { "has no address": { url: "" } },
  ],
  [
    "cloud.boxes.sleep",
    { boxId: "box" },
    { cloudBox: box },
    { "names no box": { cloudBox: { ...box, boxId: "" } } },
  ],
  [
    "cloud.boxes.delete",
    { boxId: "box" },
    { boxId: "box", deleted: true },
    { "is about another box": { boxId: "other" } },
  ],
  [
    "cloud.boxes.remove",
    { requestId: "ask", boxId: "box" },
    { requestId: "ask", boxId: "box" },
    {
      "is about another box": { boxId: "other" },
      "answers another request": { requestId: "other" },
    },
  ],
  [
    "nessaCloud.status",
    {},
    { state: "connected", account },
    {
      "is connected as nobody": { account: undefined },
      "is locked while signing in": {
        state: "locked",
        account: undefined,
        signIn: { state: "waiting" },
      },
      "opens no web page": { signIn: { state: "waiting", url: "file:///etc" } },
      "waits with a cause": { signIn: { state: "waiting", cause: "denied" } },
      "failed without a cause": { signIn: { state: "failed" } },
    },
  ],
  [
    "nessaCloudHooks.list",
    {},
    { state: "connected", streamState: "live", hooks: [hook] },
    {
      "lists hooks while locked": { state: "locked", streamState: "idle" },
      "streams while disconnected": { state: "disconnected", hooks: [] },
      "gives an address no sender can use": { hooks: [{ ...hook, url: "file:///h" }] },
    },
  ],
  [
    "nessaCloudHooks.create",
    {},
    { hook, signingSecret: "s".repeat(64), signatureHeader: "h" },
    { "gives an address no sender can use": { hook: { ...hook, url: "h" } } },
  ],
  [
    "pairing.tunnel",
    {},
    tunnel,
    {
      "is ready without an address": { address: undefined },
      "has an address while starting": { status: "starting" },
      "names a failure while ready": { failure: "f" },
    },
  ],
  [
    "remote.credential",
    { id: "r" },
    { id: "r", credential: "c" },
    { "is another gateway's": { id: "s" } },
  ],
  ["remote.remove", { id: "r" }, remote, { "removed another gateway": { id: "s" } }],
  [
    "channel.create",
    { requestId: "r" },
    { channel },
    {
      "lists twins out of order": {
        channel: { ...channel, place: { ...place, twins: [twin(other), twin(chat)] } },
      },
      "lives on a box it has no twin on": {
        channel: { ...channel, place: { ...place, twins: [twin(other)] } },
      },
    },
  ],
  [
    "channel.list",
    { after: "ch_aaaaaaaaaa" },
    { channels: [channel], complete: false, cursor: "ch_bbbbbbbbbb" },
    {
      "is whole and goes on": { complete: true },
      "is cut without a cursor": { cursor: undefined },
      "stands still": { cursor: "ch_aaaaaaaaaa" },
    },
  ],
  [
    "channel.folderRead",
    {},
    { data: "AAAA" },
    {
      "is no base64": { data: "A" },
      "is larger than a piece": {
        data: btoa("a".repeat(channelRules.copyChunkBytes + 1)),
      },
    },
  ],
  [
    "channel.folderSeed",
    { size: 1 },
    { received: 1, seeded: true },
    { "took more than there is": { received: 2 } },
  ],
  [
    "replyStyle.read",
    {},
    styles,
    {
      "names a channel without its styles": { channelId: "default" },
      "is custom without words": { nessa: { thread: { mode: "custom" } } },
      "is plain with words": { nessa: { thread: { mode: "plain", text: "t" } } },
    },
  ],
  ["apps.installed", {}, { apps: [app] }, { "is half counted": { apps: [halfCounted] } }],
  [
    "apps.install",
    { requestId: "r" },
    { requestId: "r", app },
    {
      "is another request's": { requestId: "s" },
      "is half counted": { app: halfCounted },
    },
  ],
  [
    "apps.update",
    { requestId: "r" },
    { requestId: "r", review, app },
    {
      "installed another version": { app: { ...app, digest: "b".repeat(64) } },
      "updated and still asks": { turnedOff: [], added: [] },
      "neither updated nor asks": { app: undefined },
    },
  ],
  [
    "apps.setMounted",
    { requestId: "r", appId: "app", sidebar: true },
    { requestId: "r", app: { ...app, mountedSidebar: true } },
    {
      "mounted another app": { app: { ...app, appId: "b", mountedSidebar: true } },
      "did not mount": { app },
    },
  ],
  [
    "apps.read",
    { appId: "app" },
    { transfer, review },
    {
      "holds nothing": { transfer: undefined },
      "is held twice": { package: { manifest: "AAAA", assets: [] } },
      "is another app": { review: { ...review, appId: "b" } },
    },
  ],
  [
    "apps.catalogueRead",
    { appId: "app", digest },
    { transfer, review },
    { "is another version": { review: { ...review, digest: "b".repeat(64) } } },
  ],
  [
    "apps.stop",
    { requestId: "r", appId: "app" },
    { requestId: "r", appId: "app", stopped: 1 },
    { "stopped another app": { appId: "b" } },
  ],
  [
    "apps.transferWrite",
    { transferId: chat, offset: 3, data: "AA==", last: true },
    { received: 4, complete: true },
    { "took another part": { received: 6 }, "waits for more": { complete: false } },
  ],
  [
    "apps.transferRead",
    { offset: 3 },
    { offset: 3, data: "AA==" },
    { "is another part": { offset: 0 } },
  ],
  [
    "changes.read",
    {},
    {
      state: "ready",
      version: digest,
      root: "/r",
      repository: { name: "r", branch: null, baseRef: null, baseCommit: null },
      files: [],
      offset: 1,
      next: 2,
      totals: { files: 0, additions: 0, deletions: 0 },
      truncated: false,
    },
    { "stands still": { next: 1 } },
  ],
  [
    "github.status",
    {},
    { ...github, state: "connected", account: { id: 1, login: "l" } },
    {
      "is connected as nobody": { account: undefined },
      "is signed out as somebody": { state: "signed_out" },
    },
  ],
  [
    "issue.slot",
    {},
    { issueVersion: 1, sourceVersion: 1, pageId: chat, page },
    {
      "opened nothing": { page: undefined },
      "opened twice": { transfer },
      "opened without a name": { pageId: undefined },
    },
  ],
  [
    "mcp.updateModelContext",
    { requestId: "r" },
    { requestId: "r", applied: true },
    { "was not applied": { applied: false } },
  ],
  [
    "terminal.open",
    { requestId: "r" },
    { terminal },
    {
      "asks while idle": { terminal: program({ kind: "question" }) },
      "progresses while idle": { terminal: program({ progress: 1 }) },
    },
  ],
  [
    "terminal.resumeSettings",
    {},
    { settings: { enabled: true, rules: [] }, saved: [], more: false },
    { "leaves some out of a short page": { more: true } },
  ],
  ["preview.open", {}, { ticket: chat }, { "is no ticket": { ticket: "t" } }],
  [
    "conversation.send",
    { requestId: "r", executionId: "e" },
    { executionId: "e", disposition: "queued" },
    { "is another message's": { executionId: "f" } },
  ],
  [
    "conversation.setModel",
    { requestId: "r", model: "m" },
    { requestId: "r", model: "m", approvalMode: "ask", effect: "nextTurn" },
    { "set another model": { model: "n" } },
  ],
  [
    "conversation.readAttachment",
    { attachmentId: `sha256:${digest}`, offset: 1 },
    {
      attachmentId: `sha256:${digest}`,
      mimeType: "text/plain",
      size: 4,
      offset: 1,
      data: "",
      nextOffset: 2,
    },
    {
      "is another file": { attachmentId: `sha256:${"b".repeat(64)}` },
      "is another part": { offset: 0 },
      "stands still": { nextOffset: 1 },
      "goes on past the end": { nextOffset: 4 },
    },
  ],
  [
    "conversation.readTranscript",
    { conversationId: chat, before: 5 },
    {
      conversationId: chat,
      rootConversationId: chat,
      omittedTurns: 0,
      turns: [],
      next: 4,
    },
    { "is another chat": { conversationId: other }, "stands still": { next: 5 } },
  ],
  [
    "conversation.webhook.cursor",
    { conversationId: chat, includeSourceHead: true },
    {
      scope,
      position: "1",
      resetRequired: false,
      requestId: null,
      observedSourceHead: { scope, head: "2" },
    },
    {
      "is another chat": { scope: { ...scope, stream: other } },
      "leaves out what was asked for": { observedSourceHead: undefined },
      "needs a reset without naming it": { resetRequired: true },
      "names another receiver's head": {
        observedSourceHead: { scope: { ...scope, receiver: "s" }, head: "2" },
      },
    },
  ],
  [
    "conversation.webhook.reset",
    { conversationId: chat, requestId: chat },
    { requestId: chat, receiptId: other, scope, position: "0", appliedAtMs: 1 },
    {
      "is its own receipt": { receiptId: chat },
      "is another chat": { scope: { ...scope, stream: other } },
    },
  ],
]

const alike: Partial<Record<keyof ProductMethods, readonly (keyof ProductMethods)[]>> = {
  "auth.session": ["session.refresh"],
  "boat.status": ["boat.save", "boat.signIn", "boat.cancelSignIn", "boat.disconnect"],
  "agent37.status": ["agent37.save", "agent37.disconnect"],
  "cloud.boxes.create": ["cloud.boxes.ensure"],
  "cloud.boxes.sleep": ["cloud.boxes.rename"],
  "nessaCloud.status": [
    "nessaCloud.signIn",
    "nessaCloud.cancelSignIn",
    "nessaCloud.disconnect",
  ],
  "nessaCloudHooks.list": ["nessaCloudHooks.revoke"],
  "pairing.status": ["pairing.deny", "pairing.cancel"],
  "channel.create": ["channel.setCoordinator", "channel.setDefaults", "channel.setHome"],
  "replyStyle.read": ["replyStyle.set"],
  "apps.read": ["apps.starter"],
  "github.status": [
    "github.connect",
    "github.cancel",
    "github.disconnect",
    "github.liveEvents",
  ],
  "terminal.resumeSettings": ["terminal.setResumeSettings", "terminal.forgetSaved"],
  "conversation.create": ["conversation.fork"],
  "conversation.send": ["conversation.steer"],
  "conversation.permissionReview": ["conversation.questionReview"],
  "conversation.readTranscript": ["conversation.searchTranscript"],
}
const everyCase: readonly Case[] = cases.flatMap((one) => [
  one,
  ...(alike[one[0]] ?? []).map((method): Case => [method, one[1], one[2], one[3]]),
])
const shownByTheirReaders: readonly (keyof ProductMethods)[] = [
  "agents.list",
  "agents.runtimeStatus",
  "agents.setExecutablePath",
  "apps.uninstall",
  "apps.issueCredential",
  "conversation.decisions",
  "conversation.list",
  "conversation.observe",
  "conversation.read",
  "conversation.shares",
  "issue.list",
  "issue.readSource",
  "mcp.callTool",
  "mcp.readResource",
  "terminal.list",
]

const thrown = (check: () => unknown): unknown => {
  try {
    check()
  } catch (error) {
    return error
  }
  throw new Error("the answer was accepted")
}

const reported = vi.spyOn(console, "error")
beforeEach(() => void reported.mockImplementation(() => undefined))
afterEach(() => void reported.mockReset())

describe("answers to what was asked", () => {
  it.each(everyCase)(
    "[GROUPS-007|test|answer-as-sent] %s keeps a good answer",
    (method, sent, answer) => {
      expect(checkedAnswer(method, answer, sent)).toEqual(answer)
      expect(reported).not.toHaveBeenCalled()
    },
  )

  it.each(
    everyCase.flatMap(([method, sent, answer, broken]) =>
      Object.entries(broken).map(
        ([what, parts]) =>
          [method, what, sent, without({ ...answer, ...parts })] as const,
      ),
    ),
  )(
    "[GROUPS-007|test|fields-that-disagree] %s: refuses one that %s",
    (method, _what, sent, answer) => {
      const error = thrown(() => checkedAnswer(method, answer, sent))
      expect(error).toBeInstanceOf(NessaAnswerShapeError)
      expect(error).toMatchObject({ answerOf: method, cause: expect.any(Error) })
      expect(reported).toHaveBeenCalledExactlyOnceWith((error as Error).message)
    },
  )

  it.each([
    ["conversation.archive", { requestId: "mine", applied: true }],
    ["share.grant", { requestId: "mine", applied: true }],
    ["mcp.releaseApp", { requestId: "mine", applied: true }],
  ])(
    "[GROUPS-007|test|another-request] %s refuses the answer to another request",
    (method, answer) => {
      expect(checkedAnswer(method, answer, { requestId: "mine" })).toEqual(answer)
      const error = thrown(() => checkedAnswer(method, answer, { requestId: "yours" }))
      expect(error).toBeInstanceOf(NessaAnswerShapeError)
    },
  )

  it("[GROUPS-007|test|another-request] keeps a request id the call never sent one for", () => {
    const answer = {
      scope,
      position: "0",
      resetRequired: true,
      requestId: "11111111-1111-4111-8111-111111111111",
    }
    expect(
      checkedAnswer("conversation.webhook.cursor", answer, { conversationId: chat }),
    ).toEqual(answer)
  })

  it("[GROUPS-007|test|every-rule-shown] shows every rule refusing something", () => {
    const shown = everyCase.map(([method]) => method)
    expect([...shown, ...shownByTheirReaders].sort()).toEqual(
      [...Object.keys(answerRules)].sort(),
    )
  })
})
