import { createRoot } from "react-dom/client"
import { AgentFace, FileGlyph, fileKinds } from "./icon-lab"
import { ArtifactGlyph } from "../workspace/ui/artifacts/artifact-glyph"
import { GlassFolder } from "./glass-folder"
import "../styles.css"
document.documentElement.classList.toggle("dark", !location.search.includes("light"))
const names: Record<string, string> = {
  document: "Document",
  page: "Page",
  dashboard: "Dashboard",
  spreadsheet: "Sheet",
  slides: "Slides",
  pdf: "PDF",
  word: "Word",
  text: "Text",
  image: "Image",
  video: "Video",
  audio: "Audio",
  code: "Code",
  data: "Data",
  archive: "Archive",
  other: "Other",
}
const cell = (icon: React.ReactNode, name: string) => (
  <div
    key={name}
    style={{
      display: "grid",
      justifyItems: "center",
      gap: 9,
      fontSize: 12,
      color: "var(--muted-foreground)",
    }}
  >
    <span style={{ color: "var(--foreground)" }}>{icon}</span>
    {name}
  </div>
)
void ArtifactGlyph
void fileKinds
const root = document.getElementById("root")
if (!root) throw new Error("no root")
const folders = (
  <div
    id="glass"
    style={{
      width: 590,
      boxSizing: "border-box",
      padding: "20px 0 16px",
      display: "grid",
      rowGap: 22,
      background: document.documentElement.classList.contains("dark")
        ? "#0a0a0a"
        : "#fff",
    }}
  >
    {(["milk", "mist", "glow"] as const).map((tint) => (
      <div key={tint} style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)" }}>
        {(
          [
            ["desktop-app", 25],
            ["release", 50],
            ["gateway", 125],
          ] as const
        ).map(([name, hue]) =>
          cell(
            <span className="lab-folder" style={{ width: 119 }}>
              <GlassFolder tint={tint} hue={hue} />
            </span>,
            name,
          ),
        )}
      </div>
    ))}
  </div>
)
createRoot(root).render(
  location.search.includes("glass-folders") ? (
    folders
  ) : (
    <div
      id="sheet"
      style={{
        width: 648,
        boxSizing: "border-box",
        padding: "28px 20px",
        background: document.documentElement.classList.contains("dark") ? "#111" : "#fff",
        color: "var(--foreground)",
      }}
    >
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(5, 1fr)",
          marginBottom: 32,
        }}
      >
        {(
          [
            ["claude", "Claude"],
            ["codex", "Codex"],
            ["antigravity", "Antigravity"],
            ["opencode", "OpenCode"],
            ["kiro", "Kiro"],
          ] as const
        ).map(([a, n]) => cell(<AgentFace agent={a} size={39} working={false} />, n))}
      </div>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(8, 1fr)", rowGap: 24 }}>
        {Object.keys(names).map((k) =>
          cell(<FileGlyph kind={k} size={40} />, names[k] ?? k),
        )}
      </div>
    </div>
  ),
)
