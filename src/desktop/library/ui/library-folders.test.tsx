// @vitest-environment jsdom
import { renderToStaticMarkup } from "react-dom/server"
import { expect, it } from "vitest"
import { hueOf } from "../../ui/app-face/app-face"
import type { LibraryPlace } from "../model/library-place"
import { FolderGrid } from "./library-folders"
import type { LibraryShelf } from "./use-library-shelf"

function drawn(
  naming: LibraryPlace["naming"],
  pending: LibraryShelf["folders"]["pending"],
): readonly SVGElement[] {
  const team = { gatewayId: "here", folderId: "team", name: "Team", reach: "own" }
  const shelf = {
    folders: { pending, busy: pending !== null, failed: false, mayDrop: () => false },
    tiles: [team],
    place: { naming },
    narrowed: false,
  } as unknown as LibraryShelf
  const host = document.createElement("div")
  host.innerHTML = renderToStaticMarkup(<FolderGrid shelf={shelf} />)
  return [...host.querySelectorAll<SVGElement>(".glass-folder")]
}

const hue = (folder: SVGElement | undefined) =>
  folder?.style.getPropertyValue("--folder-hue")

it("[DRAWNICON-003|test|a-made-folder-glows-in-its-name] glows in the hue of its name, and not before it has one", () => {
  const [team, fresh] = drawn({ kind: "new" } as LibraryPlace["naming"], null)
  expect(hue(team)).toBe(String(hueOf("Team")))
  expect(team?.hasAttribute("data-neutral")).toBe(false)
  expect(fresh?.hasAttribute("data-neutral")).toBe(true)
  const making = drawn(null, { kind: "create", name: "Trips" } as never)[1]
  expect(hue(making)).toBe(String(hueOf("Trips")))
  expect(making?.hasAttribute("data-neutral")).toBe(false)
})
