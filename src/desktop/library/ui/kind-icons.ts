import type { DesktopIconRole } from "../../ui/icons"
import type { LibraryKind } from "../../workspace/model/artifact-library"
import type { LibraryType } from "../model/library-ask"

export const kindIcons: Readonly<Record<LibraryKind, DesktopIconRole>> = {
  document: "file",
  page: "codeKind",
  dashboard: "dashboardKind",
  investigation: "investigationKind",
  text: "textKind",
  word: "wordKind",
  spreadsheet: "spreadsheetKind",
  slides: "slidesKind",
  pdf: "pdfKind",
  image: "picture",
  video: "videoKind",
  audio: "audioKind",
  code: "codeKind",
  data: "dataKind",
  archive: "archiveKind",
  other: "otherKind",
}

export const typeIcons: Readonly<Record<LibraryType, DesktopIconRole>> = {
  any: "library",
  ...kindIcons,
}
