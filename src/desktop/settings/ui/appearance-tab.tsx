import { useIconFamilyPreference } from "../../adapters/icon-family-preference"
import { useTintFromPicture } from "../../adapters/header-image"
import { useColorSchemePreference } from "../../adapters/color-scheme-preference"
import { useThemePreference } from "../../adapters/theme-preference"
import { useSwitchSurface } from "../../ui/surface-switch"
import { iconFamilies } from "../../model/icon-family"
import { colorSchemeChoices, type ColorSchemeChoice } from "../../model/color-scheme"
import { desktopThemes } from "../../model/theme"
import { useMotionPreference } from "../../adapters/motion-preference"
import {
  useDriftPreference,
  useGreetingPreference,
  useNewTabRecentsPreference,
  usePictureInConversationsPreference,
} from "../../adapters/window-preferences"
import { motionChoices } from "../../model/motion"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { Group, Row, Segmented, Toggle } from "./settings-controls"
import { Section } from "./settings-section"

export function AppearanceTab() {
  return (
    <>
      <Section id="theme">
        <ThemeSection />
      </Section>
      <Section id="header">
        <HeaderSection />
      </Section>
      <Section id="motion">
        <MotionSection />
      </Section>
      <Section id="new-tab">
        <NewTabSection />
      </Section>
    </>
  )
}

const colorSchemeIcons: Record<ColorSchemeChoice, DesktopIconRole> = {
  system: "device",
  light: "daylight",
  dark: "night",
}

function ThemeSection() {
  const [colorScheme, setColorScheme] = useColorSchemePreference()
  const [theme, setTheme] = useThemePreference()
  const [family, setFamily] = useIconFamilyPreference()
  const switchSurface = useSwitchSurface()
  return (
    <Group>
      <Row id="color-scheme">
        <Segmented
          value={colorScheme}
          onChange={(next) => void switchSurface(() => setColorScheme(next))}
          options={colorSchemeChoices}
          art={(id) => <DesktopIcon name={colorSchemeIcons[id]} />}
        />
      </Row>
      <Row id="theme-colour">
        <Segmented
          value={theme}
          onChange={(next) => void switchSurface(() => setTheme(next))}
          options={desktopThemes}
          art={(id) => <span className="settings-theme-dot" data-desktop-theme={id} />}
        />
      </Row>
      <Row id="icon-family">
        <Segmented value={family} onChange={setFamily} options={iconFamilies} />
      </Row>
    </Group>
  )
}

function HeaderSection() {
  const [tint, setTint] = useTintFromPicture()
  const [greeting, setGreeting] = useGreetingPreference()
  const [inConversations, setInConversations] = usePictureInConversationsPreference()
  return (
    <Group
      title="Header picture"
      note="Add or change the picture from Customize on Home."
    >
      <Row id="tint-from-picture">
        <Toggle checked={tint} onChange={setTint} />
      </Row>
      <Row id="picture-in-conversations">
        <Toggle
          checked={inConversations === "on"}
          onChange={(on) => setInConversations(on ? "on" : "off")}
        />
      </Row>
      <Row id="show-greeting">
        <Toggle
          checked={greeting === "on"}
          onChange={(on) => setGreeting(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

function NewTabSection() {
  const [recents, setRecents] = useNewTabRecentsPreference()
  return (
    <Group>
      <Row id="new-tab-recents">
        <Toggle
          checked={recents === "on"}
          onChange={(on) => setRecents(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

function MotionSection() {
  const [motion, setMotion] = useMotionPreference()
  const [drift, setDrift] = useDriftPreference()
  return (
    <Group title="Motion" note="System follows your OS Reduce motion setting.">
      <Row id="animations">
        <Segmented value={motion} onChange={setMotion} options={motionChoices} />
      </Row>
      <Row id="drifting-light">
        <Toggle checked={drift === "on"} onChange={(on) => setDrift(on ? "on" : "off")} />
      </Row>
    </Group>
  )
}
