import { memo, useCallback, useEffect, useRef, useState } from "react"
import {
  useChooseHeaderPicture,
  useHeaderFraming,
  useHeaderImage,
  useHeaderPictureUrl,
  useTintFromPicture,
} from "../adapters/header-image"
import { readImagePixels } from "../adapters/image-pixels"
import {
  defaultHeaderFraming,
  headerImageRefusalMs,
  headerImageRefusalText,
  type HeaderFraming,
  type HeaderImageRefusal,
} from "../model/header-image"
import {
  extractPalette,
  paletteCss,
  themeFromPalette,
  type PaletteColor,
} from "../model/image-palette"
import { HeaderPicture } from "./header-picture"
import { DesktopIcon } from "./icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuCheckboxItem,
  MenuItem,
  MenuLabel,
  MenuSeparator,
} from "./menu"

export function HeaderArt() {
  const [image, , clear] = useHeaderImage()
  const [framing, keepFraming] = useHeaderFraming()
  // While adjusting, the framing being tried; it replaces the kept one on Done.
  const [draft, setDraft] = useState<HeaderFraming | null>(null)
  const adjusting = draft !== null
  const adjustingRef = useRef(adjusting)
  adjustingRef.current = adjusting
  const url = useHeaderPictureUrl()
  const [refusal, setRefusal] = useState<string | null>(null)
  const headerRef = useRef<HTMLDivElement>(null)
  const [palette, setPalette] = useState<PaletteColor[]>([])
  const [tint, setTint] = useTintFromPicture()

  // The picture's main colours. A picture the webview cannot decode simply
  // has none, and the window keeps its own theme.
  useEffect(() => {
    setPalette([])
    if (!image) return
    let current = true
    readImagePixels(image)
      .then((pixels) => {
        if (current) setPalette(extractPalette(pixels))
      })
      .catch(() => {})
    return () => {
      current = false
    }
  }, [image])

  // Tinting the window: the picture's theme is written over the chosen one on
  // the surface that carries it, and taken off again, restoring that theme,
  // when the picture goes or tinting is turned off.
  useEffect(() => {
    const surface = headerRef.current?.closest<HTMLElement>("[data-desktop-theme]")
    if (!surface || !tint || palette.length === 0) return
    const theme = themeFromPalette(palette)
    surface.style.setProperty("--desktop-light-high", theme.high)
    surface.style.setProperty("--desktop-light-low", theme.low)
    surface.style.setProperty("--desktop-light-edge", theme.edge)
    surface.dataset.tintedFromPicture = ""
    return () => {
      surface.style.removeProperty("--desktop-light-high")
      surface.style.removeProperty("--desktop-light-low")
      surface.style.removeProperty("--desktop-light-edge")
      delete surface.dataset.tintedFromPicture
    }
  }, [palette, tint])

  useEffect(() => {
    if (!refusal) return
    const timer = window.setTimeout(() => setRefusal(null), headerImageRefusalMs)
    return () => window.clearTimeout(timer)
  }, [refusal])

  // A new picture starts centred, and straight into adjusting it.
  const choosePicture = useChooseHeaderPicture({
    onChosen: useCallback(() => {
      setRefusal(null)
      setDraft(defaultHeaderFraming)
    }, []),
    onRefused: useCallback(
      (reason: HeaderImageRefusal) => setRefusal(headerImageRefusalText[reason]),
      [],
    ),
  })

  return (
    <div
      ref={headerRef}
      className="desktop-header"
      data-adjusting={adjusting ? "" : undefined}
    >
      {url ? (
        <HeaderPicture
          url={url}
          framing={draft ?? framing}
          adjusting={adjusting}
          onFramingChange={setDraft}
          onDone={() => {
            if (draft) keepFraming(draft)
            setDraft(null)
          }}
          onCancel={() => setDraft(null)}
        />
      ) : (
        <div className="desktop-header-plain" />
      )}
      <div className="desktop-header-controls">
        {refusal ? (
          <span className="desktop-header-refusal" role="status">
            {refusal}
          </span>
        ) : null}
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <button type="button" className="desktop-chip desktop-header-customize">
              <DesktopIcon name="customize" />
              <span>Customize</span>
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent
            side="bottom"
            align="end"
            sideOffset={8}
            // Adjusting takes focus to the picture; the menu must not take it back.
            onCloseAutoFocus={(event) => {
              if (adjustingRef.current) event.preventDefault()
            }}
          >
            <MenuLabel>Header</MenuLabel>
            <MenuItem onSelect={choosePicture}>
              <DesktopIcon name="picture" />
              Choose image or GIF…
            </MenuItem>
            {image ? (
              <MenuItem onSelect={() => setDraft(framing)}>
                <DesktopIcon name="position" />
                Adjust position…
              </MenuItem>
            ) : null}
            {image ? (
              <MenuItem
                onSelect={() => {
                  setDraft(null)
                  clear()
                }}
              >
                <DesktopIcon name="delete" />
                Remove picture
              </MenuItem>
            ) : null}
            {image && palette.length > 0 ? (
              <>
                <MenuSeparator />
                <MenuLabel>Colors from your picture</MenuLabel>
                <div className="desktop-palette" aria-hidden="true">
                  {palette.map((entry) => (
                    <span
                      key={paletteCss(entry.color)}
                      className="desktop-palette-swatch"
                      style={{
                        background: paletteCss(entry.color),
                        flexGrow: 0.4 + entry.weight,
                      }}
                    />
                  ))}
                </div>
                <MenuCheckboxItem
                  checked={tint}
                  onCheckedChange={(checked) => setTint(checked === true)}
                  onSelect={(event) => event.preventDefault()}
                >
                  <DesktopIcon name="appearance" />
                  Tint app from picture
                </MenuCheckboxItem>
              </>
            ) : null}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </div>
  )
}

const keepAsIs = () => {}

export const HeaderSliver = memo(function HeaderSliver({ moving }: { moving: boolean }) {
  const [framing] = useHeaderFraming()
  const url = useHeaderPictureUrl(!moving)
  if (!url) return null
  return (
    <div className="desktop-header" data-sliver="" aria-hidden="true">
      <HeaderPicture
        url={url}
        framing={framing}
        adjusting={false}
        onFramingChange={keepAsIs}
        onDone={keepAsIs}
        onCancel={keepAsIs}
      />
    </div>
  )
})
