/**
 * The window's view of a provider issue's `issue.details` slot page (#2283):
 * docs/state/services/desktop/workspace/provider-slot-view.md, modelled in
 * ProviderSlotView.tla, whose steps `provider-slot.property.test.ts` replays
 * against this reducer.
 *
 * The gateway holds the truth: the issue's version and the fence (the
 * project's source version, which a source switch moves). The window hears
 * of both late, in order, through its feed (`told`), and reads the page with
 * numbered requests whose answers may arrive out of order. Only the newest
 * request's answer is painted, and only when it is from behind the fence the
 * window was told of. A newer version asks again; a new fence closes. While
 * it asks again the slot keeps painting what it had, so a new version does not
 * flash the plain issue.
 */

/** What the feed has told the window: the issue's version and the fence. */
export interface SlotTold {
  readonly version: number
  readonly fence: number
}

/** What one read answered, as the gateway read it. */
export interface SlotAnswer<Page> {
  readonly issueVersion: number
  readonly sourceVersion: number
  readonly page?: Page
}

export type SlotView<Page> =
  | { readonly state: "closed" }
  /** Asking under `request`; `painted` is what stays on screen meanwhile. */
  | {
      readonly state: "loading"
      readonly request: number
      readonly version: number
      readonly fence: number
      readonly painted?: Painted<Page>
    }
  | ({ readonly request: number; readonly fence: number } & Painted<Page>)
  /** The read failed: the plain issue, until a newer version asks again. */
  | {
      readonly state: "failed"
      readonly request: number
      readonly version: number
      readonly fence: number
    }

export type Painted<Page> =
  | { readonly state: "shown"; readonly version: number; readonly page: Page }
  | { readonly state: "plain"; readonly version: number }

export type SlotEvent<Page> =
  | { readonly kind: "open"; readonly told: SlotTold }
  | { readonly kind: "told"; readonly told: SlotTold }
  | { readonly kind: "answer"; readonly request: number; readonly answer: SlotAnswer<Page> }
  | { readonly kind: "failed"; readonly request: number }
  | { readonly kind: "close" }

/** The slot and the last request number it used. */
export interface SlotMachine<Page> {
  readonly view: SlotView<Page>
  readonly requests: number
}

export const closedSlot: SlotMachine<never> = { view: { state: "closed" }, requests: 0 }

/** The request the view waits on, for the reader to send. */
export function waitingOn<Page>(view: SlotView<Page>): number | undefined {
  return view.state === "loading" ? view.request : undefined
}

/** What is on screen now: a page, the plain issue, or nothing yet. */
export function paintedOf<Page>(view: SlotView<Page>): Painted<Page> | undefined {
  switch (view.state) {
    case "shown":
      return { state: "shown", version: view.version, page: view.page }
    case "plain":
      return { state: "plain", version: view.version }
    case "loading":
      return view.painted
    case "closed":
    case "failed":
      return undefined
  }
}

function paintedVersion<Page>(view: SlotView<Page>): number {
  return view.state === "closed" ? 0 : view.version
}

function ask<Page>(
  machine: SlotMachine<Page>,
  fence: number,
  version: number,
  painted: Painted<Page> | undefined,
): SlotMachine<Page> {
  const request = machine.requests + 1
  return {
    requests: request,
    view: {
      state: "loading",
      request,
      version,
      fence,
      ...(painted ? { painted } : {}),
    },
  }
}

export function stepSlot<Page>(
  machine: SlotMachine<Page>,
  event: SlotEvent<Page>,
): SlotMachine<Page> {
  const { view } = machine
  switch (event.kind) {
    case "open":
      return view.state === "closed" ? ask(machine, event.told.fence, 0, undefined) : machine
    case "close":
      return view.state === "closed" ? machine : { ...machine, view: { state: "closed" } }
    case "told": {
      if (view.state === "closed") return machine
      if (event.told.fence !== view.fence)
        return { ...machine, view: { state: "closed" } }
      // A newer version than the one painted asks again, which also retires
      // a request still waiting; anything else keeps the slot as it is.
      if (event.told.version > paintedVersion(view))
        return ask(machine, view.fence, paintedVersion(view), paintedOf(view))
      return machine
    }
    case "answer": {
      if (view.state !== "loading" || event.request !== view.request) return machine
      // From past a fence the window has not been told of: the feed's news of
      // it closes the slot, so the answer is dropped, not painted.
      if (event.answer.sourceVersion !== view.fence) return machine
      const version = event.answer.issueVersion
      const page = event.answer.page
      return {
        ...machine,
        view:
          page === undefined
            ? { state: "plain", request: view.request, fence: view.fence, version }
            : { state: "shown", request: view.request, fence: view.fence, version, page },
      }
    }
    case "failed":
      if (view.state !== "loading" || event.request !== view.request) return machine
      return {
        ...machine,
        view: {
          state: "failed",
          request: view.request,
          fence: view.fence,
          version: view.version,
        },
      }
  }
}
