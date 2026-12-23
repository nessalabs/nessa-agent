export type {
  DocName,
  DocSession,
  KeptDoc,
  LiveDocKey,
  LiveDocs,
  Lost,
} from "./application/ports"
export { isLive, offersEditing, type LiveShown } from "./model/shown"
export { gatewayLiveDocs } from "./adapters/gateway/live-docs"
export { gatewayStandings } from "./adapters/gateway/standings"
export { windowKeeping, windowOutboxes } from "./adapters/window-storage"
export type { DocClient } from "./adapters/gateway/doc-link"
export { useLiveDoc, type LiveDocView } from "./ui/use-live-doc"
export { useKeepName, useKeptName, type NamedDoc } from "./ui/use-kept-name"
export { notSavedNote, overNote } from "./ui/words"
