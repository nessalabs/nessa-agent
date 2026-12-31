import type { Feature, State } from "@nessalabs/lightbox"
import { useEffect, useState } from "react"
import { Provider } from "react-redux"
import { projectLanding } from "../../../issues/adapters/store/link-landing"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import {
  panelLanding,
  previewLink,
  type LinkLanding,
} from "../../adapters/store/link-commands"
import { fakeSource, testStore } from "../../testing"
import { LinkPreviewHost } from "./link-preview-host"

function PopUp({ landing }: { landing: LinkLanding }) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  useEffect(() => {
    let gone = false
    void (async () => {
      const made = testStore(fakeSource())
      await made.dispatch(loadWorkspace())
      made.dispatch(openSession({ sessionId: "b" }))
      made.dispatch(previewLink({ url: "https://notes.example/read" }))
      if (!gone) setStore(made)
    })()
    return () => {
      gone = true
    }
  }, [landing])
  return store ? (
    <Provider store={store}>
      <div data-surface="window" style={{ height: "calc(100vh - 32px)" }}>
        <LinkPreviewHost landing={landing} />
      </div>
    </Provider>
  ) : null
}

export default {
  title: "Window/Link pop-up",
  about: "A clicked link, shown over the window until it is kept or closed.",
  widths: [1280],
} satisfies Feature

export const ProjectView: State = {
  render: () => <PopUp landing={projectLanding} />,
}

export const ThreePanes: State = {
  render: () => <PopUp landing={panelLanding} />,
}
