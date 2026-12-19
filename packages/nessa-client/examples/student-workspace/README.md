# Student Workspace — Official Nessa Sample App

An official Nessa-themed static `AppPackage` and typed `@nessa/client` domain workspace built for [Mountable Nessa Apps (#2362)](../../../../docs/design/mounted-apps.md) and [`MNTAPP-004`](../../../../design/features/desktop/mounted-apps.md).

## What Is Included

- `workspace.ts` — Pure TypeScript domain module (zero direct wall-clock reads; accepts explicit `nowMs` / clock arguments) and `@nessa/client` gateway adapter (`StudentGatewayBridge`):
  - **Hard Due-Date vs. Do-Date separation:** Keeps LMS `dueAt` immutable while `moveDoDate` updates `plannedFor`, refusing moves on fixed-time events (`kind: "exam" | "shift"`).
  - **Compound Brain Dump splitter (`splitBrainDump`):** Splits on `" and "`, `";"`, `","`, and newlines, routing segments to matching courses by course code (`BIO 104`, `CS 220`, `MATH 241`, `HIST 115`) or professor surname (`Patel`, `Chen`, `Rostova`, `Okafor`), falling back to `Life & Admin`.
  - **Mistake-driven Weak Spots store:** Deduplicates repeated misses per course/topic, supports `markMastered` and `removeWeakSpot`, and exports clean Markdown (`exportWeakSpotsMarkdown`) and RFC-4180 Anki `.csv` (`exportWeakSpotsAnkiCsv`).
  - **Active Recall spoiler-blur:** Keeps `spoilerBlur: true` on cited slides while a quiz question is active and unblurs once answered.
  - **`StudentGatewayBridge`:** Wraps `NessaClient` (`server.health()`, `conversation.list()`, `voice.status()`) gracefully when connected while keeping local workspace flows functional offline or unlinked.
- `workspace.test.ts` — Vitest suite verifying `MNTAPP-004` (`student-workspace-core` and `student-workspace-package`).
- `index.html` — Self-contained static HTML app aligned with [`design.md`](../../../../design.md) (`AGENT_ICON_WASH` pale radial bloom + film grain restricted to the quiet header and empty-state grounds, circular generative mark, frosted translucent surfaces, `0.5px` hairline rims, and `13px` typography). Consumes injected host CSS tokens (`--background`, `--foreground`, `--desktop-sidebar-material`, `--desktop-card-rim`, `--desktop-radius`, `--nessa-font-sans`) and updates live on JSON-RPC 2.0 `nessa/host-context` messages from `SandboxedDocumentFrame`.
- `manifest.json` — Valid `AppPackage` manifest matching `crates/nessa-app-package` (`schemaVersion: 1`, static page with zero server or capability requests, exact `index.html` byte count and lowercase SHA-256).

## Running Tests & Verification

From the repository root:

```sh
pnpm exec vitest run packages/nessa-client/examples/student-workspace/workspace.test.ts
pnpm --dir packages/nessa-client typecheck
pnpm lint
```

## Previewing Standalone

Open `index.html` directly in any browser (or serve this directory statically) to explore Today & This Week, Compound Brain Dump, Course & Life Hubs, Active Recall with cited-slide spoiler blur, and Weak Spots export. Use the `Dark` / `Light` toggle in the lower-left footer to preview theme tokens locally.

## Installing & Mounting in Nessa

Because `manifest.json` + `index.html` form a self-contained static `AppPackage` (no `server`, no network calls, classic inline script/style compatible with `cspPolicy()`), you can review, install, and pin it into Nessa's sidebar via `@nessa/client`:

```ts
import { readFileSync } from "node:fs"
import { resolve } from "node:path"

const dir = "packages/nessa-client/examples/student-workspace"
const manifestBytes = readFileSync(resolve(dir, "manifest.json"))
const htmlBytes = readFileSync(resolve(dir, "index.html"))

const pkg = {
  manifest: manifestBytes.toString("base64"),
  assets: [{ path: "index.html", bytes: htmlBytes.toString("base64") }],
}

const review = await client.apps.review(pkg)
await client.apps.install(pkg, review.digest, crypto.randomUUID())
```

Once installed, pin `student-workspace` to the desktop sidebar from Settings or via `apps.setMounted({ requestId, appId: "student-workspace", sidebar: true })`. When mounted, `SandboxedDocumentFrame` injects Nessa's active theme tokens and delivers live light/dark updates over JSON-RPC 2.0 `nessa/host-context`.

## Optional Live Gateway Bridge Usage

To connect the TypeScript domain layer to a running Nessa gateway using an outside-app key (`Settings › Apps › Outside apps`):

```ts
import {
  StudentGatewayBridge,
  createStudentNessaOpener,
} from "./workspace.js"

const bridge = new StudentGatewayBridge(createStudentNessaOpener())
await bridge.connect(process.env.NESSA_KEY!)
const snapshot = await bridge.snapshot()
console.log(snapshot.conversations, snapshot.voice)
bridge.disconnect()
```
