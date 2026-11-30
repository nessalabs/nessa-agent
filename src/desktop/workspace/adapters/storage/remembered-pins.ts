import type { RememberedPins } from "../../application/ports"
import { parsePins, serializePins } from "../../model/output-pins"

const key = "nessa.desktop.workspace.output-pins"

export function rememberedPins(
  storage: () => Pick<Storage, "getItem" | "setItem"> = () => window.localStorage,
): RememberedPins {
  return {
    read() {
      try {
        return parsePins(storage().getItem(key))
      } catch {
        return []
      }
    },
    write(pins) {
      try {
        storage().setItem(key, serializePins(pins))
      } catch {
        return
      }
    },
  }
}
