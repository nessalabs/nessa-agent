import { CodeBlockProvider } from "@nessa-ui/react/code-block"
import type { ReactNode } from "react"
import { createRoot } from "react-dom/client"
import { receiveOutputFile } from "../../../../host"
import "../../../styles.css"
import { OutputWindow } from "./output-window"

const token = window.location.hash.slice(1)
const root = createRoot(document.getElementById("root") as HTMLElement)
const render = (window: ReactNode) =>
  root.render(<CodeBlockProvider mode="dark">{window}</CodeBlockProvider>)
render(<OutputWindow file={undefined} />)
void receiveOutputFile(token).then(
  (file) => {
    if (file) document.title = file.name
    render(<OutputWindow file={file ?? null} />)
  },
  () => render(<OutputWindow file={null} />),
)
