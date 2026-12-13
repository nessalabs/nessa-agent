import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../styles.css"
import { SurfaceLoadFailure } from "./lazy-surface"
import { Card, crashed } from "./surface-failure-card"

const params = new URLSearchParams(location.search)
document.documentElement.classList.toggle("dark", params.get("theme") !== "light")
const error =
  params.get("state") === "unloaded"
    ? new SurfaceLoadFailure("Artifact", new TypeError("Failed to fetch"), () => {})
    : crashed
const root = document.getElementById("root")
if (root)
  createRoot(root).render(
    <div style={{ blockSize: "100vh" }}>
      <Card error={error} overlay={params.get("place") === "overlay"} />
    </div>,
  )
