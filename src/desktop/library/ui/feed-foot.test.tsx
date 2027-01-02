// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../store"
import { createQuestionFlights } from "../../workspace/application/question-flights"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  silentChatActs,
} from "../../workspace/testing"
import { noFeed, type LibraryFeed } from "../model/library-feed"
import { FeedFoot } from "./library-gallery"

const feed: LibraryFeed = {
  ...noFeed,
  gateways: [
    {
      gatewayId: "a",
      kinds: [],
      apps: [],
      ask: null,
      waiting: [],
      next: "first",
      loading: false,
      whole: true,
      refused: null,
    },
  ],
}

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

class AlwaysSeen {
  private readonly seen: IntersectionObserverCallback
  constructor(seen: IntersectionObserverCallback) {
    this.seen = seen
  }
  observe() {
    this.seen(
      [{ isIntersecting: true } as IntersectionObserverEntry],
      this as unknown as IntersectionObserver,
    )
  }
  disconnect() {}
}

afterEach(() => vi.unstubAllGlobals())

it("[LIBACT-006|test|pages-wait-for-places] asks for a further page only once the rows drawn have a place", () => {
  vi.stubGlobal("IntersectionObserver", AlwaysSeen)
  const more = vi.fn()
  const host = document.createElement("div")
  const root = createRoot(host)
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
  })
  const draw = (waiting: boolean) =>
    act(() =>
      root.render(
        <Provider store={store}>
          <FeedFoot feed={feed} waiting={waiting} onMore={more} onAgain={() => {}} />
        </Provider>,
      ),
    )
  draw(true)
  expect(more).not.toHaveBeenCalled()
  draw(false)
  expect(more).toHaveBeenCalledOnce()
  act(() => root.unmount())
})
