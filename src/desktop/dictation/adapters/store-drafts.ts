import type { DesktopStore } from "../../store"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { spokenMark } from "../../workspace/application/usecases/composer-speech"
import { speakingSession } from "../../workspace/application/workspace-state"
import type { DictationDrafts } from "../../../dictation/application/ports"

export function storeDrafts(store: DesktopStore): DictationDrafts {
  const workspace = () => store.getState().workspace
  return {
    mark: (sessionId, at) => spokenMark(workspace(), sessionId, at),
    begin: (sessionId, mark) => {
      store.dispatch(workspaceActions.speechBegan({ sessionId, mark }))
      return speakingSession(workspace()) === sessionId
    },
    speaking: () => speakingSession(workspace()),
    end: (sessionId, words) => {
      store.dispatch(workspaceActions.speechEnded({ sessionId, words }))
    },
    cancel: (sessionId, words) => {
      store.dispatch(workspaceActions.speechCancelled({ sessionId, words }))
    },
    onChange: (listener) => store.subscribe(listener),
  }
}
