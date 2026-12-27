import { parseTranscriptView } from "../../model/transcript-view"
import { storedPreference } from "../../../adapters/stored-preference"

const transcriptViewPreference = storedPreference({
  key: "nessa.desktop.transcript-view",
  event: "nessa:desktop-transcript-view",
  parse: parseTranscriptView,
})

export const useTranscriptViewPreference = transcriptViewPreference.usePreference
