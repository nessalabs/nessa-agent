export type {
  DocName,
  DocSession,
  KeptDoc,
  LiveDocKey,
  LiveDocs,
  Lost,
} from "./application/ports"
export { isLive, offersEditing, type LiveShown } from "./model/shown"
export { loadedLiveDocs } from "./adapters/loaded-live-docs"
export { gatewayStandings } from "./adapters/gateway/standings"
export type { DocClient } from "./adapters/gateway/gateway-docs"
export { useLiveDoc, type LiveDocView } from "./ui/use-live-doc"
export { useKeepName, useKeptName, type NamedDoc } from "./ui/use-kept-name"
export { notSavedNote, overNote } from "./ui/words"
