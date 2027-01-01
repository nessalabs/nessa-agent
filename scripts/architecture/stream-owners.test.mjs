import assert from "node:assert/strict"
import test from "node:test"

import { streamOwnerViolations } from "./stream-owners.mjs"

const importLine = ["import type { ClientGroups }", "fr" + "om", '"@nessa/client"'].join(
  " ",
)

const secondChatClient = `
export function sharesGateway({ connected }) {
  return {
    async readChat(conversationId) {
      const { conversation } = await connected()
      return sessions.get(conversationId)
    },
    followChat(conversationId) {
      void (async () => {
        const client = await connected()
        for await (const seen of client.sessions.followView(conversationId)) void seen
      })()
    },
  }
}
`

test("a second conversation client in the window is refused", () => {
  const violations = streamOwnerViolations(
    "src/desktop/shares/adapters/shares-gateway.ts",
    secondChatClient,
  )
  assert.equal(violations.length, 1)
  assert.match(violations[0], /gateway-source\.ts already owns/)
})

test("only the chat core asks for a change of model, for both apps", () => {
  const call = "await connected.chat.setModel(params, { requestId })"
  for (const path of [
    "src/desktop/workspace/adapters/gateway/gateway-source.ts",
    "src/conversation/adapters/gateway/effects.ts",
  ])
    for (const text of [call, "chat().setAgent(params, options)"])
      assert.equal(streamOwnerViolations(path, text).length, 1, `${path}: ${text}`)
  assert.deepEqual(
    streamOwnerViolations("src/chat-core/adapters/ask-for-model.ts", call),
    [],
  )
})

test("each way of opening a conversation is caught on its own", () => {
  for (const line of [
    "connected.sessions.followView(id, { signal })",
    "connected().sessions.followList({ archived })",
    "await sessions.getEarlier(id, before, after)",
    "client.sessions.follow(id)",
    'request({ method: "sessions.followView" })',
    'request({ method: "sessions.follow" })',
    "method: 'sessions.listAll'",
    'send({ method: "sessions.get", params })',
  ])
    assert.ok(
      streamOwnerViolations("src/desktop/voice/adapters/chat.ts", line).some((v) =>
        /a conversation's read and live view/.test(v),
      ),
      line,
    )
})

test("a second follower of one artifact is refused", () => {
  for (const line of [
    "client.artifacts.follow(id, { signal })",
    'request({ method: "artifacts.follow" })',
  ]) {
    const refused = (path) =>
      streamOwnerViolations(path, line).some((v) =>
        /an artifact followed by itself/.test(v),
      )
    assert.ok(refused("src/desktop/library/adapters/follow.ts"), line)
    assert.ok(
      !refused("src/desktop/workspace/adapters/gateway/artifact-changes.ts"),
      line,
    )
  }
})

test("the owner, its fake and tests may open it", () => {
  for (const path of [
    "src/desktop/workspace/adapters/gateway/gateway-source.ts",
    "src/desktop/workspace/adapters/gateway/fake-gateway.ts",
    "src/desktop/shares/adapters/shares-gateway.test.ts",
    "src/desktop/workspace/testing.ts",
  ])
    assert.deepEqual(streamOwnerViolations(path, secondChatClient), [], path)
})

test("the panel has its own owner, and the window's owner is not it", () => {
  assert.deepEqual(
    streamOwnerViolations(
      "src/conversation/adapters/gateway/effects.ts",
      "connected().sessions.followView(id)",
    ),
    [],
  )
  assert.match(
    streamOwnerViolations(
      "src/panel/ui/app.tsx",
      "connected().sessions.followView(id)",
    )[0],
    /effects\.ts already owns/,
  )
})

test("the issue feed and the agent catalogue have one owner per window", () => {
  const issues = "c.issues.follow({}, { signal })"
  assert.match(
    streamOwnerViolations("src/desktop/home/adapters/feed.ts", issues).join("\n"),
    /issue feed, which src\/desktop\/issues\/adapters\/gateway\/issue-gateway\.ts already owns/,
  )
  assert.deepEqual(
    streamOwnerViolations("src/desktop/issues/adapters/gateway/issue-gateway.ts", issues),
    [],
  )
  assert.match(
    streamOwnerViolations("src/panel/adapters/issues.ts", issues).join("\n"),
    /issue feed, which no module of this window opens yet/,
  )
  for (const code of [
    "c?.agents.follow({ signal })",
    'call("agents.follow")',
    "await c.agents.list()",
  ])
    assert.match(
      streamOwnerViolations("src/desktop/models/agents.ts", code).join("\n"),
      /agent catalogue, which src\/desktop\/workspace\/adapters\/gateway\/gateway-source\.ts already owns/,
    )
  assert.deepEqual(
    streamOwnerViolations(
      "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      "await c.agents.list()",
    ).filter((violation) => violation.includes("agent catalogue")),
    [],
  )
})

test("Nessa Cloud's webhooks have one owner", () => {
  const refused = (line) =>
    streamOwnerViolations("src/desktop/home/adapters/hooks.ts", line).filter(
      (violation) => violation.includes("Nessa Cloud webhooks"),
    )
  for (const action of [
    "listWebhooks",
    "createWebhook",
    "setWebhookSigningSecret",
    "revokeWebhook",
    "listWebhookDeadLetters",
    "removeWebhookDeadLetter",
  ]) {
    const line = `(await connected()).cloud.${action}(params)`
    assert.equal(refused(line).length, 1, line)
    assert.deepEqual(
      streamOwnerViolations(
        "src/desktop/settings/adapters/nessa-cloud-webhooks-gateway.ts",
        line,
      ),
      [],
      line,
    )
  }
  assert.deepEqual(refused("(await connected()).cloud.getUsage()"), [])
})

test("reaching a chat another way is refused too", () => {
  for (const line of [
    "const { followView } = c.sessions",
    "const { follow } = (await connected()).sessions",
    "const { get } = c.sessions",
    "createConversationReadTools({ conversation })",
    'readonly sessions: Pick<ClientGroups["sessions"], "rename" | "get">',
    'import "./a.css"\nconst x = await gw.sessions.get(id)\n' + importLine,
    'const ui = import("./ui")\nconst x = await gw.sessions.get(id)\n' + importLine,
  ])
    assert.ok(
      streamOwnerViolations("src/desktop/shares/adapters/x.ts", line).length > 0,
      line,
    )
})

test("store subscriptions and code outside src are not gateway streams", () => {
  for (const [path, text] of [
    ["src/desktop/workspace/ui/overview/overview.tsx", "store.subscribe(listener)"],
    ["src/desktop/voice/application/call-chat.ts", "chats.subscribe(onChange)"],
    ["src/desktop/installed-apps/model/outside-keys.ts", 'chats: ["sessions.get"]'],
    [
      "src/desktop/settings/adapters/rules.ts",
      'sessions: Pick<ClientGroups["sessions"], "rename">',
    ],
    ["src/desktop/settings/adapters/rules.ts", importLine],
    [
      "packages/nessa-client/src/entrances/connected-client.ts",
      "client.sessions.followView(id)",
    ],
  ])
    assert.deepEqual(streamOwnerViolations(path, text), [], path)
})

test("a second issue view, chat view or composer is refused, and so is a second path to an issue's or a chat's words", () => {
  const cases = [
    [
      "src/desktop/shares/ui/shared-issue.tsx",
      "const card = useIssueDetail(board, id)",
      /the one issue view/,
    ],
    [
      "src/desktop/shares/ui/shared-chat.tsx",
      "<ReadOnlyTranscript messages={messages} />",
      /the one chat view/,
    ],
    [
      "src/desktop/shares/ui/shared-chat.tsx",
      "<Transcript sessionId={id} />",
      /the one chat view/,
    ],
    [
      "src/desktop/shares/ui/sharee-composer.tsx",
      "<Composer text={text} />",
      /the one chat composer/,
    ],
    [
      "src/desktop/shares/adapters/shares-gateway.ts",
      "await issues.comment({ owner, issue, body })",
      /an issue's reads and comments/,
    ],
    [
      "src/desktop/shares/adapters/shares-gateway.ts",
      "await issues.readText({ owner, issue })",
      /an issue's reads and comments/,
    ],
    [
      "src/desktop/shares/adapters/shares-gateway.ts",
      'await sessions.addNote(id, text, "record_only", {})',
      /a conversation's messages and notes/,
    ],
    [
      "src/desktop/shares/adapters/shares-gateway.ts",
      "await conversation.submit(prepared)",
      /a conversation's messages and notes/,
    ],
    ...[
      "await connected.chat.send(prepared)",
      "await client.chat.addNote(note, { requestId })",
      'type Sends = Pick<ClientChat, "readReview" | "send">',
    ].map((line) => [
      "src/desktop/shares/adapters/shares-gateway.ts",
      line,
      /a conversation's messages and notes/,
    ]),
  ]
  for (const [path, line, stream] of cases)
    assert.ok(
      streamOwnerViolations(path, line).some((violation) => stream.test(violation)),
      line,
    )
})

test("the one views and their data owners may draw and write them", () => {
  const cases = [
    [
      "src/desktop/issues/ui/issue-detail.tsx",
      "const card = useIssueDetail(project, issueId)",
    ],
    [
      "src/desktop/workspace/ui/panes/conversation.tsx",
      "<Transcript sessionId={id} /> <Composer text={t} />",
    ],
    [
      "src/desktop/issues/adapters/gateway/issue-gateway.ts",
      "await issues.comment({ issue, body })",
    ],
    [
      "src/desktop/workspace/adapters/gateway/gateway-source.ts",
      'sessions.addNote(id, t, "record_only", {})',
    ],
    ["src/panel/ui/app.tsx", "<Transcript messages={messages} />"],
  ]
  for (const [path, line] of cases)
    assert.deepEqual(streamOwnerViolations(path, line), [], `${path}: ${line}`)
})

test("the waiting phones have one reader in the window", () => {
  for (const line of [
    'client.on("pairings.waitingChanged", heard)',
    "const items = pairingWaiting(payload).items",
  ]) {
    assert.ok(
      streamOwnerViolations("src/desktop/settings/adapters/phones.ts", line).some(
        (violation) => /devices-gateway\.ts already owns/.test(violation),
      ),
      line,
    )
    assert.deepEqual(
      streamOwnerViolations("src/desktop/devices/adapters/devices-gateway.ts", line),
      [],
    )
  }
})

test("the plugins the person could add have one reader in the window", () => {
  for (const line of [
    "const entries = await gateway.catalogue()",
    "await client.plugins.getCatalogPackage(appId, digest)",
    'await session.request("plugins.listCatalog", {})',
  ]) {
    assert.ok(
      streamOwnerViolations("src/desktop/settings/ui/plugins-tab.tsx", line).some(
        (violation) => /use-app-catalogue\.ts/.test(violation),
      ),
      line,
    )
    assert.deepEqual(
      streamOwnerViolations("src/desktop/installed-apps/ui/use-app-catalogue.ts", line),
      [],
    )
  }
})

test("the client's grouped calls are streams too, by the method each one sends", () => {
  for (const [line, stream] of [
    ["await calls.issues.addComment({ issue, body })", /an issue's reads and comments/],
    ["await calls.cloud.changeDoc({ liveId, data, piece })", /a live document's joins/],
    ["await calls.issues.getGithubFeed({})", /the GitHub issues and pull requests feed/],
    ["await organization.getLink()", /organization link status/],
    ["await calls.sessions.get({ conversationId })", /a conversation's read/],
    [
      'readonly artifacts: Pick<ClientGroups["artifacts"], "addReply">',
      /a session's artifact reads and writes/,
    ],
  ])
    assert.ok(
      streamOwnerViolations("src/desktop/home/adapters/second.ts", line).some(
        (violation) => stream.test(violation),
      ),
      line,
    )
  assert.deepEqual(
    streamOwnerViolations(
      "src/desktop/home/adapters/second.ts",
      'await calls.issues.create({ title }); type A = Pick<ClientGroups["artifacts"], "publish">',
    ),
    [],
  )
})
