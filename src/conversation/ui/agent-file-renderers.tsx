import type { FilePreviewRendererMap } from "@nessa-ui/react/file-preview/file-preview-context"
import { FilePreviewMarkdown } from "@nessa-ui/react/file-preview/file-preview-markdown"
import { agentMarkdownElements } from "./agent-markdown"

export const agentFileRenderers: FilePreviewRendererMap = {
  markdown: (props) => (
    <FilePreviewMarkdown {...props} components={agentMarkdownElements} />
  ),
}
