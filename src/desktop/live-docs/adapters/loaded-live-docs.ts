import type {
  DocConnection,
  DocSession,
  DocSessionListener,
  LiveDocs,
} from "../application/ports"

export function loadedLiveDocs(load: () => Promise<LiveDocs>): LiveDocs {
  const docs = load()
  docs.catch((cause: unknown) => console.error("Live documents did not load", cause))
  return {
    keepName: async (key, about) => (await docs).keepName(key, about),
    kept: async () => (await docs).kept(),
    session: (key, host) => {
      const session = docs.then((ready) => ready.session(key, host))
      session.catch(() => {})
      return { open: (listener) => openWhenLoaded(session, listener) }
    },
  }
}

function openWhenLoaded(
  session: Promise<DocSession>,
  listener: DocSessionListener,
): DocConnection {
  let connection: DocConnection | undefined
  let hasLeft = false
  session.then(
    (ready) => {
      if (!hasLeft) connection = ready.open(listener)
    },
    () => {
      if (!hasLeft) listener.ended("failed")
    },
  )
  return {
    change: (update) => connection?.change(update),
    presence: (at) => connection?.presence(at),
    saveVersion: async () => connection?.saveVersion() ?? { refused: "away" },
    leave: () => {
      hasLeft = true
      connection?.leave()
    },
  }
}
