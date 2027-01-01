import "./product-shapes-at-once.js"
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
  issuedAtSeconds: 5,
  expiresAtSeconds: 6,
  revokedAtSeconds: null,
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
const account = { account: "a" }
const hook = {
  hookId: chat,
  label: "l",
  provider: "custom",
  sessionId: chat,
  url: "https://hooks.example/h",
  createdAtSeconds: 1,
  deliveredCount: 0,
  needsSigningSecret: false,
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
  remoteGatewayId: "r",
  sshAlias: "host",
  gatewayId: "gateway",
  buildVersion: "1",
  localPort: 1,
  addedAtSeconds: 1,
}
const twin = (box: string) => ({ box, project: "ch_aaaaaaaaaa" })
const place = { revision: 1, homeBox: chat, twins: [twin(chat), twin(other)] }
const project = {
  owner: { kind: "person", id: "p" },
  projectId: "default",
  name: "n",
  folder: "/f",
  folderMade: true,
  agent: null,
  model: null,
  approvalMode: "ask",
  notes: "",
  createdAtMs: 1,
  coordinatorSessionId: null,
  coordinatorOn: false,
  place,
  twinOf: null,
  ownBranches: true,
}
const plain = { mode: "plain" }
const styles = { nessa: {}, effective: { coordinator: plain, session: plain } }
const everyStep = ["planning", "plan_review", "work", "work_review", "docs"].map(
  (step) => ({
    step,
  }),
)
const app = {
  pluginId: "app",
  packageVersion: "1",
  digest,
  views: [],
  commands: [],
  sessions: 1,
  running: 0,
}
const halfCounted = { ...app, running: undefined }
const review = {
  pluginId: "app",
  packageVersion: "1",
  entrypoint: "index.html",
  assetCount: 1,
  digest,
  requestedCapabilities: [],
  desktop: [],
  trust: "local",
  views: [],
  tools: [],
}
const transfer = { transferId: chat, size: 1, digest }
const page = { uri: "ui://a/b", html: "<p>", inputJson: "{}" }
const github = { state: "signed_out", installUrl: "https://github.example" }
const terminal = {
  terminalId: `t_${"0".repeat(32)}`,
  title: "t",
  kind: "shell",
  ofRequestId: "the-opener",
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
  expiresAtSeconds: null,
  complete: true,
  grants: credential.grants,
  methods: ["gateway.getHealth"],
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
  ruleId: "rule",
  projectId: "default",
  text: "t",
  state: "confirmed",
  revision: 1,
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
const helperNote = { noteId: "note", text: "t", source: "s" }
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
    "plugins.revokeCredentials",
    { pluginId: "app", requestId: "r" },
    { pluginId: "app", requestId: "r", revoked: 1 },
    { "is another app": { pluginId: "other" } },
  ],
  [
    "artifacts.read",
    { offset: 3, maxBytes: 9, size: 4 },
    { offset: 3, data: "AA==" },
    { "is another range": { offset: 0 }, "is short": { data: "" } },
  ],
  [
    "attachments.beginUpload",
    { requestId: "r" },
    {
      requestId: "r",
      state: "upload_required",
      ticket: "a".repeat(64),
      expiresAtMs: 1,
      digest: null,
      mediaType: null,
      size: null,
    },
    {
      "owes an upload without a ticket": { ticket: null },
      "owes an upload of stored bytes": { size: 1 },
    },
  ],
  [
    "issues.listChildren",
    { issue: "iss_1" },
    { items: [], complete: true },
    { "ends early with no way on": { complete: false } },
  ],
  [
    "issues.setSource",
    { projectId: "default", requestId: "r" },
    {
      projectId: "default",
      source: { kind: "github", repository: "a/b", repositoryId: 1, state: "armed" },
      sync: { state: "idle", sourceRevision: 1 },
    },
    {
      "is a provider still arming": { source: { kind: "provider", state: "pending" } },
    },
  ],
  [
    "connection.get",
    {},
    session,
    {
      "grants another organization": { grants: strangersGrant.grants },
      "names a method twice": { methods: ["gateway.getHealth", "gateway.getHealth"] },
    },
  ],
  [
    "pairings.create",
    {},
    { code: "ABCD-EFGH", status: enrollment },
    { "says the same person of a phone": { status: samePhone } },
  ],
  [
    "pairings.list",
    {},
    { complete: true, items: [enrollment] },
    { "says the same person of a phone": { items: [samePhone] } },
  ],
  [
    "pairings.approve",
    {},
    { status: enrollment },
    { "says the same person of a phone": { status: samePhone } },
  ],
  [
    "pairings.get",
    {},
    enrollment,
    { "says the same person of a phone": { class: "phone" } },
  ],
  [
    "agents.listDetails",
    {},
    { items: [agent], snapshotId: 1, gatewayEpoch: epoch },
    {
      "describes one twice": { items: [agent, agent] },
      "launches nothing it can name": { items: [{ ...agent, kind: "standard-acp" }] },
    },
  ],
  [
    "agents.checkRuntimes",
    {},
    { generations: [generation], gatewayEpoch: epoch },
    { "names one twice": { generations: [generation, generation] } },
  ],
  [
    "agents.updateRuntimes",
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
    "projects.listRules",
    {},
    { projectId: "default", items: [projectRule], proposals: [], truncated: false },
    { "lists one twice": { items: [projectRule, projectRule] } },
  ],
  [
    "decisions.showAnyway",
    {},
    { ask },
    { "recommends what it does not offer": { ask: outOfReach } },
  ],
  [
    "decisions.listSettled",
    {},
    { items: [logged] },
    {
      "is about another question": { items: [{ ...logged, askId: "b".repeat(32) }] },
      "recommends what it does not offer": { items: [{ ...logged, ask: outOfReach }] },
    },
  ],
  [
    "decisions.getOverview",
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
        revision: 1,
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
    { complete: true, revision: "1", items: [server] },
    {
      "runs nothing": { items: [without({ ...server, command: undefined })] },
      "runs here and elsewhere": {
        items: [{ ...server, mcpServerId: "i", url: "https://u" }],
      },
    },
  ],
  [
    "mcpServers.check",
    {},
    { complete: true, tools: [] },
    { "is cut without a reason": { complete: false } },
  ],
  [
    "sessions.create",
    { sessionId: chat, requestId: "r" },
    { sessionId: chat },
    { "is another chat": { sessionId: other } },
  ],
  [
    "sessions.getActiveTurn",
    { sessionId: chat },
    { sessionId: chat, turnId: null },
    { "is another chat": { sessionId: other } },
  ],
  [
    "sessions.getEarlier",
    { sessionId: chat },
    {
      sessionId: chat,
      messages: [],
      tools: [],
      handoffs: [],
      more: false,
      truncated: false,
    },
    { "is another chat": { sessionId: other } },
  ],
  [
    "sessions.addNote",
    { requestId: "r" },
    { requestId: "r", messageId: "m", acceptedAtMs: 1, deliveryState: "pending" },
    { "started without a turn": { deliveryState: "assigned" } },
  ],
  [
    "sessions.getNote",
    { ofRequestId: "r" },
    { ofRequestId: "r", found: false },
    { "describes what it did not find": { messageId: "m" } },
  ],
  [
    "sessions.setApprovalMode",
    { requestId: "r", mode: "ask" },
    { requestId: "r", mode: "ask" },
    { "set another mode": { mode: "full" } },
  ],
  [
    "gateway.setAutoContinue",
    { requestId: "r", enabled: true },
    { requestId: "r", enabled: true },
    { "set the opposite": { enabled: false } },
  ],
  [
    "reviews.read",
    { offset: 3, maxBytes: 9 },
    review3,
    {
      "is another part": { offset: 0 },
      "is shorter than the part": { totalBytes: 5 },
      "starts past the end": { totalBytes: 3 },
    },
  ],
  [
    "sessions.getIdentity",
    { sessionId: chat },
    {
      sessionId: chat,
      rootSessionId: chat,
      model: "m",
      approvalMode: "ask",
      subagents: [],
      truncated: false,
      ownershipKnown: true,
      guidance: "g",
    },
    { "is another chat": { sessionId: other } },
  ],
  [
    "credentials.issue",
    { requestId: "r" },
    { credential, secret: "s" },
    {
      "ends before it starts": { credential: { ...credential, expiresAtSeconds: 5 } },
      "grants another organization": { credential: strangersGrant },
    },
  ],
  [
    "credentials.list",
    { after: "a" },
    { items: [credential], outdated: ["b"], next: "b" },
    {
      "names an outdated credential it does not list": { outdated: ["c"] },
      "goes back": { items: [{ ...credential, id: "A" }], next: "A" },
      "continues from another place": { next: "c" },
      "grants another organization": { items: [strangersGrant] },
    },
  ],
  [
    "credentials.revoke",
    { requestId: "r", credentialId: "b" },
    { credentialId: "b", revision: 1 },
    { "is another credential": { credentialId: "c" } },
  ],
  [
    "machines.getOverview",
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
    "boat.getStatus",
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
    "agent37.getStatus",
    {},
    { state: "connected", template: "t" },
    {
      "is connected without a template": { template: undefined },
      "is locked with a template": { state: "locked" },
    },
  ],
  [
    "boxes.list",
    {},
    {
      items: [box, { ...box, state: "asking", machine: undefined, url: undefined }],
      complete: true,
      otherMachines: [{ cloud: "boat", id: "vm-2" }],
      unread: [],
    },
    {
      "names none": { items: [{ ...box, name: "" }] },
      "refuses without a reason": { items: [{ ...box, state: "refused" }] },
      "gives a reason for nothing": { items: [{ ...box, refusedFor: "gone" }] },
    },
  ],
  [
    "boxes.create",
    { boxId: "box" },
    { cloudBox: box, credential: "c" },
    {
      "gives an empty credential": { credential: "" },
      "gives a box without an address": { cloudBox: { ...box, url: undefined } },
      "gives a box that is not made": { cloudBox: { ...box, state: "setting_up" } },
    },
  ],
  [
    "boxes.wake",
    { boxId: "box" },
    { boxId: "box", url: "u" },
    { "has no address": { url: "" } },
  ],
  [
    "boxes.sleep",
    { boxId: "box" },
    { cloudBox: box },
    { "names no box": { cloudBox: { ...box, boxId: "" } } },
  ],
  [
    "boxes.delete",
    { boxId: "box" },
    { boxId: "box", deleted: true },
    { "is about another box": { boxId: "other" } },
  ],
  [
    "boxes.remove",
    { requestId: "ask", boxId: "box" },
    { requestId: "ask", boxId: "box" },
    {
      "is about another box": { boxId: "other" },
      "answers another request": { requestId: "other" },
    },
  ],
  [
    "cloud.getStatus",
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
    "webhooks.list",
    {},
    { state: "connected", streamState: "live", items: [hook] },
    {
      "lists hooks while locked": { state: "locked", streamState: "idle" },
      "streams while disconnected": { state: "disconnected", items: [] },
      "gives an address no sender can use": { items: [{ ...hook, url: "file:///h" }] },
    },
  ],
  [
    "webhooks.create",
    {},
    { hook, signingSecret: "s".repeat(64), signatureHeader: "h" },
    { "gives an address no sender can use": { hook: { ...hook, url: "h" } } },
  ],
  [
    "pairings.getTunnel",
    {},
    tunnel,
    {
      "is ready without an address": { address: undefined },
      "has an address while starting": { status: "starting" },
      "names a failure while ready": { failure: "f" },
    },
  ],
  [
    "remoteGateways.getCredential",
    { remoteGatewayId: "r" },
    { remoteGatewayId: "r", credential: "c" },
    { "is another gateway's": { remoteGatewayId: "s" } },
  ],
  [
    "remoteGateways.remove",
    { remoteGatewayId: "r" },
    remote,
    { "removed another gateway": { remoteGatewayId: "s" } },
  ],
  [
    "projects.create",
    { requestId: "r" },
    { project },
    {
      "lists twins out of order": {
        project: { ...project, place: { ...place, twins: [twin(other), twin(chat)] } },
      },
      "lives on a box it has no twin on": {
        project: { ...project, place: { ...place, twins: [twin(other)] } },
      },
    },
  ],
  [
    "projects.list",
    { after: "ch_aaaaaaaaaa" },
    { items: [project], complete: false, next: "ch_bbbbbbbbbb" },
    {
      "is whole and goes on": { complete: true },
      "is cut without a cursor": { next: undefined },
      "stands still": { next: "ch_aaaaaaaaaa" },
    },
  ],
  [
    "projects.readFolderPack",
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
    "projects.writeFolderPack",
    { size: 1 },
    { received: 1, seeded: true },
    { "took more than there is": { received: 2 } },
  ],
  [
    "replyStyles.get",
    {},
    styles,
    {
      "names a channel without its styles": { projectId: "default" },
      "is custom without words": { nessa: { session: { mode: "custom" } } },
      "is plain with words": { nessa: { session: { mode: "plain", text: "t" } } },
    },
  ],
  [
    "projectTools.get",
    { projectId: "ch_bbbbbbbbbb" },
    {
      projectId: "ch_bbbbbbbbbb",
      usual: { keys: "off" },
      project: { services: "always" },
      effective: { services: "always", keys: "off", database: "helps", api: "helps" },
      suggestions: true,
      suggestion: { viewId: "a".repeat(32), state: "added", tools: ["services"] },
    },
    {
      "shows another way than was chosen": {
        effective: { services: "always", keys: "helps", database: "helps", api: "helps" },
      },
      "names a project without its choices": { project: undefined },
      "suggests without a project": {
        projectId: undefined,
        project: undefined,
        effective: { services: "helps", keys: "off", database: "helps", api: "helps" },
      },
      "suggests a tool twice": {
        suggestion: { viewId: "a".repeat(32), state: "open", tools: ["api", "api"] },
      },
    },
  ],
  [
    "stepAgents.get",
    { projectId: "ch_bbbbbbbbbb" },
    { projectId: "ch_bbbbbbbbbb", steps: everyStep },
    {
      "has its steps in another order": { steps: [...everyStep].reverse() },
      "has a step twice": { steps: [...everyStep.slice(1), everyStep[1]] },
    },
  ],
  ["plugins.list", {}, { items: [app] }, { "is half counted": { items: [halfCounted] } }],
  [
    "plugins.install",
    { requestId: "r" },
    { requestId: "r", plugin: app },
    {
      "is another request's": { requestId: "s" },
      "is half counted": { plugin: halfCounted },
    },
  ],
  [
    "plugins.update",
    { requestId: "r" },
    { requestId: "r", review, plugin: app },
    {
      "installed another version": { plugin: { ...app, digest: "b".repeat(64) } },
      "updated and still asks": { turnedOff: [], added: [] },
      "neither updated nor asks": { plugin: undefined },
    },
  ],
  [
    "plugins.setPinned",
    { requestId: "r", pluginId: "app", sidebar: true },
    { requestId: "r", plugin: { ...app, mountedSidebar: true } },
    {
      "mounted another app": { plugin: { ...app, pluginId: "b", mountedSidebar: true } },
      "did not mount": { plugin: app },
    },
  ],
  [
    "plugins.getPackage",
    { pluginId: "app" },
    { transfer, review },
    {
      "holds nothing": { transfer: undefined },
      "is held twice": { package: { manifest: "AAAA", assets: [] } },
      "is another app": { review: { ...review, pluginId: "b" } },
    },
  ],
  [
    "plugins.getCatalogPackage",
    { pluginId: "app", digest },
    { transfer, review },
    { "is another version": { review: { ...review, digest: "b".repeat(64) } } },
  ],
  [
    "plugins.stopSessions",
    { requestId: "r", pluginId: "app" },
    { requestId: "r", pluginId: "app", stopped: 1 },
    { "stopped another app": { pluginId: "b" } },
  ],
  [
    "plugins.writeTransfer",
    { transferId: chat, offset: 3, data: "AA==", last: true },
    { received: 4, complete: true },
    { "took another part": { received: 6 }, "waits for more": { complete: false } },
  ],
  [
    "plugins.readTransfer",
    { offset: 3 },
    { offset: 3, data: "AA==" },
    { "is another part": { offset: 0 } },
  ],
  [
    "changes.list",
    {},
    {
      state: "ready",
      version: digest,
      root: "/r",
      repository: {
        name: "r",
        github: null,
        branch: null,
        baseRef: null,
        baseCommit: null,
      },
      items: [],
      offset: 1,
      next: 2,
      totals: { files: 0, additions: 0, deletions: 0 },
      truncated: false,
    },
    { "stands still": { next: 1 } },
  ],
  [
    "github.getStatus",
    {},
    { ...github, state: "connected", account: { id: 1, login: "l" } },
    {
      "is connected as nobody": { account: undefined },
      "is signed out as somebody": { state: "signed_out" },
    },
  ],
  [
    "issues.openSlot",
    {},
    { issueRevision: 1, sourceRevision: 1, pageId: chat, page },
    {
      "opened nothing": { page: undefined },
      "opened twice": { transfer },
      "opened without a name": { pageId: undefined },
    },
  ],
  [
    "mcpApps.setModelContext",
    { requestId: "r" },
    { requestId: "r", applied: true },
    { "was not applied": { applied: false } },
  ],
  [
    "terminals.open",
    { requestId: "r" },
    { terminal },
    {
      "asks while idle": { terminal: program({ kind: "question" }) },
      "progresses while idle": { terminal: program({ progress: 1 }) },
    },
  ],
  [
    "terminals.getResumeSettings",
    {},
    { settings: { enabled: true, rules: [] }, saved: [], more: false },
    { "leaves some out of a short page": { more: true } },
  ],
  ["previews.open", {}, { ticket: chat }, { "is no ticket": { ticket: "t" } }],
  [
    "sessions.send",
    { requestId: "r", turnId: "e" },
    { turnId: "e", disposition: "queued" },
    { "is another message's": { turnId: "f" } },
  ],
  [
    "sessions.setModel",
    { requestId: "r", model: "m" },
    { requestId: "r", model: "m", approvalMode: "ask", effect: "nextTurn" },
    { "set another model": { model: "n" } },
  ],
  [
    "attachments.read",
    { attachmentId: `sha256:${digest}`, offset: 1 },
    {
      attachmentId: `sha256:${digest}`,
      mediaType: "text/plain",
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
    "sessions.getTranscript",
    { sessionId: chat, before: 5 },
    {
      sessionId: chat,
      rootSessionId: chat,
      omittedTurns: 0,
      items: [],
      next: 4,
    },
    { "is another chat": { sessionId: other }, "stands still": { next: 5 } },
  ],
  [
    "sessions.getWebhookCursor",
    { sessionId: chat, includeSourceHead: true },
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
    "sessions.resetWebhookCursor",
    { sessionId: chat, requestId: chat },
    { requestId: chat, receiptId: other, scope, position: "0", appliedAtMs: 1 },
    {
      "is its own receipt": { receiptId: chat },
      "is another chat": { scope: { ...scope, stream: other } },
    },
  ],
]

const alike: Partial<Record<keyof ProductMethods, readonly (keyof ProductMethods)[]>> = {
  "connection.get": ["connection.refresh"],
  "boat.getStatus": [
    "boat.connect",
    "boat.signIn",
    "boat.cancelSignIn",
    "boat.disconnect",
  ],
  "agent37.getStatus": ["agent37.connect", "agent37.disconnect"],
  "boxes.create": ["boxes.ensure"],
  "boxes.sleep": ["boxes.rename"],
  "cloud.getStatus": ["cloud.signIn", "cloud.cancelSignIn", "cloud.disconnect"],
  "webhooks.list": ["webhooks.setSigningSecret", "webhooks.revoke"],
  "pairings.get": ["pairings.deny", "pairings.cancel"],
  "projects.create": [
    "projects.setCoordinator",
    "projects.setDefaults",
    "projects.setHome",
    "projects.setOwnBranches",
  ],
  "replyStyles.get": ["replyStyles.set"],
  "projectTools.get": [
    "projectTools.set",
    "projectTools.setSuggestions",
    "projectTools.answerSuggestion",
  ],
  "stepAgents.get": ["stepAgents.set"],
  "plugins.getPackage": ["plugins.createStarter"],
  "github.getStatus": [
    "github.connect",
    "github.cancelConnect",
    "github.disconnect",
    "github.setLiveEvents",
  ],
  "terminals.getResumeSettings": ["terminals.setResumeSettings", "terminals.deleteSaved"],
  "sessions.create": ["sessions.fork"],
  "sessions.send": ["sessions.steer"],
  "reviews.read": ["questions.read"],
  "sessions.getTranscript": ["sessions.searchTranscript"],
}
const everyCase: readonly Case[] = cases.flatMap((one) => [
  one,
  ...(alike[one[0]] ?? []).map((method): Case => [method, one[1], one[2], one[3]]),
])
const shownByTheirReaders: readonly (keyof ProductMethods)[] = [
  "agents.list",
  "agents.listRuntimes",
  "agents.setExecutablePath",
  "plugins.uninstall",
  "plugins.issueCredential",
  "sessions.listDecisions",
  "sessions.list",
  "sessions.listAll",
  "sessions.get",
  "grants.list",
  "issues.list",
  "issues.getSource",
  "mcpApps.callTool",
  "mcpApps.getResource",
  "terminals.list",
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
    ["sessions.archive", { requestId: "mine", applied: true }],
    ["shares.set", { requestId: "mine", applied: true }],
    ["mcpApps.release", { requestId: "mine", applied: true }],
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
      checkedAnswer("sessions.getWebhookCursor", answer, { sessionId: chat }),
    ).toEqual(answer)
  })

  it("[GROUPS-007|test|every-rule-shown] shows every rule refusing something", () => {
    const shown = everyCase.map(([method]) => method)
    expect([...shown, ...shownByTheirReaders].sort()).toEqual(
      [...Object.keys(answerRules)].sort(),
    )
  })
})
