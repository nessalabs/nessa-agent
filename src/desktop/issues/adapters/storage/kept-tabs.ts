import type { KeptText } from "../../../workspace/application/ports"

const key = "nessa.desktop.open-tabs"

export function keptTabsStorage(
  storage: () => Pick<Storage, "getItem" | "setItem"> = () => window.localStorage,
): KeptText {
  return {
    read() {
      try {
        return storage().getItem(key)
      } catch (cause) {
        console.warn("The open tabs could not be read", cause)
        return null
      }
    },
    write(text) {
      try {
        storage().setItem(key, text)
      } catch (cause) {
        console.warn("The open tabs could not be kept", cause)
      }
    },
  }
}
