import { createRoot } from "react-dom/client"
import { receiveOutputFile } from "../../../../host"
import "../../../styles.css"
import { OutputWindow } from "./output-window"

const token = window.location.hash.slice(1)
const root = createRoot(document.getElementById("root") as HTMLElement)
root.render(<OutputWindow file={undefined} />)
void receiveOutputFile(token).then(
  (file) => {
    if (file) document.title = file.name
    root.render(<OutputWindow file={file ?? null} />)
  },
  () => root.render(<OutputWindow file={null} />),
)
