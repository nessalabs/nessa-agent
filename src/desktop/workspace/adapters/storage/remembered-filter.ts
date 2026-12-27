import type { RememberedFilter } from "../../application/ports"
import { parseFilter, serializeFilter } from "../../model/overview/filter"

const key = "nessa.desktop.workspace.overview-filter"

export function rememberedFilter(
  storage: () => Pick<Storage, "getItem" | "setItem"> = () => window.localStorage,
): RememberedFilter {
  return {
    read() {
      try {
        return parseFilter(storage().getItem(key))
      } catch {
        return parseFilter(null)
      }
    },
    write(filter) {
      try {
        storage().setItem(key, serializeFilter(filter))
      } catch (ignored) {
        void ignored
      }
    },
  }
}
