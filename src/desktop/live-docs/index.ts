export type {
  DocName,
  DocSession,
  KeptDoc,
  LiveDocKey,
  LiveDocs,
  Lost,
  SavedVersion,
} from "./application/ports"
export { isLive, offersEditing, type LiveShown } from "./model/shown"
export { loadedLiveDocs } from "./adapters/loaded-live-docs"
export { gatewayStandings } from "./adapters/gateway/standings"
export type { DocClient } from "./adapters/gateway/gateway-docs"
export { useLiveDoc, type LiveDocView } from "./ui/use-live-doc"
export { useKeepName, useKeptName, type NamedDoc } from "./ui/use-kept-name"
export { notSavedNote, overNote } from "./ui/words"
export {
  encodeRangeAnchor,
  MAX_RELPOS_BYTES,
  resolveRangeAnchor,
  type AbsoluteRange,
  type RelativeRangeAnchor,
} from "./adapters/yjs/relative-anchors"
export {
  decodeSyncFrame,
  encodeSyncFrame,
  FRAME_VERSION,
  MAX_DOC_ID_BYTES,
  MAX_FRAME_PAYLOAD,
  type FrameDecodeError,
  type FrameDecodeResult,
  type SyncFrame,
  type SyncMessage,
} from "./adapters/gateway/binary-sync-codec"
export {
  createBinaryWsDocClient,
  type BinarySocket,
  type BinaryWsClientOptions,
  type BinaryWsDocClient,
} from "./adapters/gateway/binary-ws-client"
export type { BinaryWsEndpoint } from "./adapters/gateway/binary-ws-docs"
