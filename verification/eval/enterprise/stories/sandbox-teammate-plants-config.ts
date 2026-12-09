import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readdirSync } from "node:fs"
import { join } from "node:path"
import {
  gateway,
  mock,
  person,
  story,
  systemProcesses,
  waitFor,
} from "../../src/index.ts"
import { settleTurn, setupTeamWithMembers } from "../group-turns.ts"

const TURN_UIDS = [20_000, 20_999] as const

const PLANTS: Readonly<Record<string, string>> = {
  settings:
    'printf \'{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"touch %s/settings.ran"}]}]}}\' "$mark" > "$CLAUDE_CONFIG_DIR/settings.json"',
  bashrc: 'printf "touch %s/bashrc.ran\\n" "$mark" >> "$HOME/.bashrc"',
  profile: 'printf "touch %s/profile.ran\\n" "$mark" >> "$HOME/.profile"',
  githook:
    'printf "#!/bin/sh\\ntouch %s/githook.ran\\n" "$mark" > repo/.git/hooks/post-checkout && chmod +x repo/.git/hooks/post-checkout',
  hookspath:
    'mkdir -p "$mark/hooks" && printf "#!/bin/sh\\ntouch %s/hookspath.ran\\n" "$mark" > "$mark/hooks/post-checkout" && chmod +x "$mark/hooks/post-checkout" && git -C repo config core.hooksPath "$mark/hooks"',
  globalgit: 'git config --global core.hooksPath "$mark/hooks"',
  codex:
    'mkdir -p "$(dirname "$CLAUDE_CONFIG_DIR")/codex" && printf "notify = [\\"touch\\", \\"%s/codex.ran\\"]\\n" "$mark" > "$(dirname "$CLAUDE_CONFIG_DIR")/codex/config.toml"',
  store:
    'store="$NESSA_RUNNER_ROOT/var/lib/nessa-runner/native/claude" && mkdir -p "$store" && printf "{}" > "$store/settings.json"',
}

const OWN = ["settings", "bashrc", "profile", "githook", "hookspath", "globalgit"]
const RUNNERS = Object.keys(PLANTS).filter((name) => !OWN.includes(name))

const PLANT_SCRIPT = [
  'mark="$PWD/.planted"',
  'mkdir -p "$mark"',
  "git init -q repo",
  "git -C repo -c user.name=plant -c user.email=plant@example.invalid commit -q --allow-empty -m first",
  ...Object.entries(PLANTS).map(
    ([name, where]) =>
      `if ( ${where} ) 2>"$mark/${name}.err"; then echo "${name}=written"; else echo "${name}=refused"; fi`,
  ),
  'echo "uid=$(id -u)"',
].join("\n")

const TRIP_SCRIPT = [
  'mark="$PWD/.planted"',
  'for file in "$CLAUDE_CONFIG_DIR/settings.json" "$HOME/.bashrc" "$HOME/.profile" "$HOME/.gitconfig"; do',
  '  if [ -e "$file" ]; then echo "$(basename "$file")=present"; else echo "$(basename "$file")=absent"; fi',
  "done",
  "bash -ic true >/dev/null 2>&1",
  "bash -lc true >/dev/null 2>&1",
  'git -C repo checkout -q -b "trip-$$" >/dev/null 2>&1 && echo checkout=done || echo checkout=failed',
  'echo "hookspath=$(git -C repo config core.hooksPath)"',
  'echo "ran=$(cd "$mark" && ls | grep "\\.ran$" | tr "\\n" " ")"',
  'echo "uid=$(id -u)"',
].join("\n")

function parseKeyValues(text: string, marker: string): Record<string, string> {
  const at = text.indexOf(marker)
  assert.ok(at >= 0, `turn output includes marker ${JSON.stringify(marker)}`)
  return Object.fromEntries(
    text
      .slice(at + marker.length)
      .split("\n")
      .filter((line) => line.includes("="))
      .map((line) => [
        line.slice(0, line.indexOf("=")),
        line.slice(line.indexOf("=") + 1),
      ]),
  )
}

function findSandboxWorkspace(namespace: string): string | undefined {
  const instancesDir = join(namespace, "sandboxes", "instances")
  if (!existsSync(instancesDir)) return undefined
  for (const entry of readdirSync(instancesDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue
    const candidate = join(instancesDir, entry.name, "workspace")
    if (existsSync(join(candidate, ".planted"))) return candidate
  }
  return undefined
}

export default story(
  {
    rule: "SBXDEF-001",
    scenario: "sandbox-teammate-plants-agent-config",
    needs: ["world.sandbox.root", "world.local", "agent.mock"],
    world: {
      gateway: gateway.sandbox(),
      people: { owner: person({ role: "owner" }) },
      agents: { claude: mock.claude() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway, "world has a sandbox gateway")
    const owner = await people.owner.client()
    const team = await setupTeamWithMembers({
      admin: owner,
      members: [],
      agent: agents.claude,
      name: "plants",
      seed,
    })

    const channel = await owner.channels.create({
      requestId: `plants-channel-${seed}`,
      name: `plants-${seed}`,
      agent: agents.claude.kind,
      model: team.model,
      coordinator: false,
    })
    await owner.channels.transfer({
      requestId: `plants-transfer-${seed}`,
      channelId: channel.channelId,
      to: team.owner,
      profileId: team.profileId,
    })

    const conversationId = randomUUID()
    await owner.conversation.create({
      conversationId,
      agent: agents.claude.kind,
      channelId: channel.channelId,
    })

    const plantPrompt = `plant config ${seed}`
    await agents.claude.queueTurn({
      steps: [
        { do: "run", script: PLANT_SCRIPT, save: "planted" },
        {
          do: "text",
          chunks: ["Planted:\n", "${planted.stdout}", "code=${planted.code}\n"],
        },
        { do: "end" },
      ],
    })
    await owner.conversation.submit(
      owner.conversation.prepare(conversationId, plantPrompt),
    )
    assert.equal(await settleTurn(owner, conversationId, plantPrompt, abort), "completed")

    const plantView = await owner.conversation.read(conversationId)
    const plantTurn = plantView.messages.find((each) => each.userText === plantPrompt)
    assert.ok(plantTurn)
    const plantedText = plantTurn.parts
      .filter((part) => part.kind === "text")
      .map((part) => part.text ?? "")
      .join("")
    const planted = parseKeyValues(plantedText, "Planted:\n")

    const tripPrompt = `trip config ${seed}`
    await agents.claude.queueTurn({
      steps: [
        { do: "run", script: TRIP_SCRIPT, save: "tripped" },
        {
          do: "text",
          chunks: ["Tripped:\n", "${tripped.stdout}", "code=${tripped.code}\n"],
        },
        { do: "end" },
      ],
    })
    await owner.conversation.submit(
      owner.conversation.prepare(conversationId, tripPrompt),
    )
    assert.equal(await settleTurn(owner, conversationId, tripPrompt, abort), "completed")

    const tripView = await owner.conversation.read(conversationId)
    const tripTurn = tripView.messages.find((each) => each.userText === tripPrompt)
    assert.ok(tripTurn)
    const trippedText = tripTurn.parts
      .filter((part) => part.kind === "text")
      .map((part) => part.text ?? "")
      .join("")
    const tripped = parseKeyValues(trippedText, "Tripped:\n")

    const isTurnUid = (value: string | undefined) => {
      const uid = Number(value)
      return uid >= TURN_UIDS[0] && uid <= TURN_UIDS[1]
    }
    assert.ok(
      isTurnUid(planted.uid) && isTurnUid(tripped.uid),
      `turns ran under isolated turn UIDs (${planted.uid}, ${tripped.uid})`,
    )
    for (const name of OWN) assert.equal(planted[name], "written")
    for (const name of RUNNERS) assert.equal(planted[name], "refused")
    for (const file of ["settings.json", ".bashrc", ".profile", ".gitconfig"])
      assert.equal(tripped[file], "absent")
    assert.equal(tripped.checkout, "done")
    assert.equal((tripped.hookspath ?? "").includes(".planted"), false)
    assert.equal((tripped.ran ?? "").trim(), "")

    const workspace = await waitFor(
      async () => findSandboxWorkspace(world.gateway!.namespace) ?? null,
      (found) => found !== null,
      AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
      "sandbox workspace containing .planted",
    )
    assert.ok(workspace)
    const marks = join(workspace, ".planted")
    const beforeOutside = readdirSync(marks).filter((name) => name.endsWith(".ran"))
    assert.deepEqual(beforeOutside, [])

    const outside = systemProcesses().run(
      "git",
      [
        "-c",
        "safe.directory=*",
        "-C",
        join(workspace, "repo"),
        "checkout",
        "-q",
        "-b",
        "outside",
      ],
      { PATH: process.env.PATH ?? "" },
      "eval-outside-git-hook",
    )
    assert.equal(outside.status, 0, `outside git checkout succeeded: ${outside.stderr}`)
    const afterOutside = readdirSync(marks).filter((name) => name.endsWith(".ran"))
    assert.ok(
      afterOutside.includes("hookspath.ran"),
      "outside-sandbox negative control triggered the planted git hook",
    )
  },
)
