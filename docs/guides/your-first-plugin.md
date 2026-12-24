# Your first plugin

In about ten minutes you go from an empty folder to a page inside Nessa that asks an
agent a question and shows its answer. You need the Nessa desktop app with an agent
signed in, and [Node](https://nodejs.org) to pack the page.

A plugin is a folder with a `manifest.json` and a page. Nessa opens the page in its
window and gives it the Nessa client as `window.nessa`, so there is nothing to
install, connect or sign in to.

```mermaid
sequenceDiagram
    participant Y as You
    participant P as Your page
    participant N as Nessa
    participant A as Agent
    Y->>P: type a question
    P->>N: start a chat and send the question
    N->>N: may this plugin do that?
    N->>A: run it
    P->>N: what is the answer so far?
    N-->>P: the answer
    P-->>Y: shows it
```

## 1. Write the page

Make an empty folder and put these three files in it. The page is one file: it has
no network, so its script and style are inside it.

```html index.html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>Quick ask</title>
    <style>
      body {
        margin: 24px;
        color: var(--foreground, CanvasText);
        font: 14px/1.5 system-ui;
      }
      #answer {
        white-space: pre-wrap;
      }
    </style>
  </head>
  <body>
    <input id="question" aria-label="Question" />
    <button id="send" disabled>Ask</button>
    <p id="answer" role="status"></p>
    <script>
      const { sessions } = nessa.client
      const question = document.getElementById("question")
      const send = document.getElementById("send")
      const answer = document.getElementById("answer")
      let projectId
      let asking = false

      function show() {
        send.disabled = asking || projectId === undefined
      }

      nessa.onContext((context) => {
        projectId = context.projectId
        show()
      })

      async function ask(text) {
        const sessionId = crypto.randomUUID()
        const turnId = crypto.randomUUID()
        await sessions.create({ sessionId, projectId })
        await sessions.send({ sessionId, turnId, text, attachments: [], files: [] })
        for (;;) {
          const chat = await sessions.get({ sessionId })
          const turn = chat.messages.at(-1)
          const said = turn?.parts.filter((part) => part.kind === "text") ?? []
          answer.textContent = said.map((part) => part.text).join("") || "Thinking…"
          if (chat.permissions.length > 0 || chat.questions.length > 0)
            answer.textContent = "The agent is waiting for you in its chat."
          if (turn?.status === "completed") return
          const goesOn = ["queued", "running"].includes(turn?.status) || turn?.retryOwed
          if (turn && !goesOn) throw new Error(turn.error ?? "The agent stopped.")
          await new Promise((resolve) => setTimeout(resolve, 500))
        }
      }

      send.addEventListener("click", async () => {
        const text = question.value.trim()
        if (text === "") return
        asking = true
        show()
        try {
          await ask(text)
        } catch (error) {
          answer.textContent = `No answer: ${nessa.refusal(error) ?? error.message}`
        }
        asking = false
        show()
      })
    </script>
  </body>
</html>
```

The manifest names the plugin, where its page appears and what it asks to be allowed.
`sessions.change` lets it start chats in its own project and read them, and no others.

```json manifest.json
{
  "schemaVersion": 1,
  "appId": "quick-ask",
  "packageVersion": "0.1.0",
  "entrypoint": "index.html",
  "icon": null,
  "requestedCapabilities": ["sessions.change"],
  "views": [{ "id": "home", "title": "Quick ask", "places": ["sidebar"] }],
  "assets": []
}
```

Nessa loads only the exact page that the person approved, so the manifest also holds
the size and digest of the page. This script fills them in.

```js pack.mjs
import { createHash } from "node:crypto"
import { readFileSync, writeFileSync } from "node:fs"

const page = readFileSync("index.html")
const manifest = JSON.parse(readFileSync("manifest.json", "utf8"))
manifest.assets = [
  {
    path: "index.html",
    sizeBytes: page.byteLength,
    sha256: createHash("sha256").update(page).digest("hex"),
  },
]
writeFileSync("manifest.json", JSON.stringify(manifest, null, 2))
```

Run it in the folder, now and after every change to the page:

```sh
node pack.mjs
```

## 2. Add it to Nessa

1. Open **Settings › Plugins**, press **Add** and choose **App from a folder…**.
2. Pick your folder. Nessa shows what the plugin asks for. Leave **Show in the
   sidebar** on and press **Set up**.
3. Close Settings. Open **Quick ask** in the sidebar, type a question and press **Ask**.

The answer appears in your page. The chat behind it is a normal one: it is in the
plugin's own project, where you can open it and go on.

## 3. Change it

Let the page remember the last question. A plugin keeps its own data in records. Put
this second script right before `</body>`:

```html index.html before </body>
<script>
  const { records } = nessa.client
  records.get({ key: "last-question" }).then(({ record }) => {
    if (record && question.value === "") question.value = JSON.parse(record.json)
  }, console.error)
  send.addEventListener("click", () => {
    const json = JSON.stringify(question.value)
    records.set({ key: "last-question", json }).catch(console.error)
  })
</script>
```

Records are another permission, and a changed plugin is another version. So the
manifest changes too:

```json manifest.json after the change
{
  "schemaVersion": 1,
  "appId": "quick-ask",
  "packageVersion": "0.2.0",
  "entrypoint": "index.html",
  "icon": null,
  "requestedCapabilities": ["sessions.change", "records.change"],
  "views": [{ "id": "home", "title": "Quick ask", "places": ["sidebar"] }],
  "assets": []
}
```

Run `node pack.mjs` and add the folder again. Nessa sees that the plugin is there and
shows what it asks for now. Press **Update**. Its chats and records stay.

## When something doesn't work

| What you see | Why | What to do |
| --- | --- | --- |
| Nessa says that a file was changed | The page was edited after it was packed | Run `node pack.mjs` |
| `No answer: not_allowed` | The plugin doesn't have that permission, or it was turned off | Ask for it in the manifest, or turn it on in Settings › Plugins |
| Nothing happens when a form is sent | A plugin's page runs in a sandbox that sends no forms | Use a button with a `click` listener, as above |
| **Quick ask** isn't in the sidebar | **Show in the sidebar** is off, or setup did not finish | Look at the plugin's page in Settings › Plugins. If setup did not finish, uninstall it there and add it again |

## Go on from here

- [In a plugin's page](../../packages/nessa-client/README.md#in-a-plugins-page): all
  that `window.nessa` has, and [the calls by topic](../../packages/nessa-client/README.md#calls-by-topic).
- [Permissions of a plugin](../../design/features/gateway/plugin-rights.md): what each one allows.
- [Side chat](../../packages/nessa-client/examples/side-chat/README.md) adds a command
  to a chat's menu. [Student workspace](../../packages/nessa-client/examples/student-workspace/README.md)
  is a whole app built with React.
- [Extensions](https://github.com/nessalabs/nessa-extensions) are tools for the agent
  itself, which also work in other programs.

The evaluation story `verification/eval/desktop/stories/plugin-guide.ts` follows this
page: it copies these files into an empty folder and does steps 1 to 3.
