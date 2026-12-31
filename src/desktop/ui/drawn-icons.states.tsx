import type { Feature, State } from "@nessalabs/lightbox"
import { libraryKinds } from "../workspace/model/artifact-library"
import { AppFace, type FaceKind } from "./app-face/app-face"
import { FileGlyph } from "./file-glyph/file-glyph"
import { GlassFolder } from "./folder/glass-folder"

export default {
  title: "Shared/Folder, file and agent icons",
} satisfies Feature

const row = { display: "flex", flexWrap: "wrap", gap: 20, padding: 20 } as const

const faces: readonly FaceKind[] = [
  ...["claude", "codex", "antigravity", "opencode", "kiro"].map(
    (agent) => ({ kind: "agent", agent }) as const,
  ),
  { kind: "terminal" },
  { kind: "draft" },
  { kind: "newTab" },
  { kind: "app", appId: "notes", name: "Notes" },
  { kind: "app", appId: "student-workspace", name: "Student workspace" },
  { kind: "app", appId: "experiments", name: "Experiments" },
  { kind: "app", appId: "imessage", name: "iMessage" },
  { kind: "site", icon: null },
]

export const AgentTiles: State = {
  render: () => (
    <>
      {[16, 40].map((size) => (
        <div key={size} style={row}>
          {faces.map((face) => (
            <AppFace key={JSON.stringify(face)} face={face} size={size} />
          ))}
        </div>
      ))}
    </>
  ),
}

export const FileKinds: State = {
  render: () => (
    <>
      {[20, 56].map((size) => (
        <div key={size} style={row}>
          {[...libraryKinds, "file" as const].map((kind) => (
            <FileGlyph key={kind} kind={kind} size={size} />
          ))}
        </div>
      ))}
    </>
  ),
}

export const Folders: State = {
  render: () => (
    <div style={row}>
      {[20, 90, 150, 250, 310, null].map((hue) => (
        <div key={String(hue)} style={{ width: 128 }}>
          <GlassFolder hue={hue} />
        </div>
      ))}
    </div>
  ),
}
