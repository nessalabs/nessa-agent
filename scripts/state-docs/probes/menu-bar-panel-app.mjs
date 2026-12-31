const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "host-startup-menu-bar-panel-app"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const anyPanel = (mutate) => (spec) => off("OwnPanelOnly")(mutate(spec))
const oneLaunch = (mutate) => (spec) =>
  replaceOnce(mutate(spec), "/\\ launches < 2", "/\\ launches < 1")
const noDrops = (mutate) => (spec) =>
  replaceOnce(mutate(spec), "(installing # 0 /\\ ~dropped /\\ launches = 1)", "FALSE")
const steadyGateway = (mutate) => (spec) =>
  replaceOnce(
    mutate(spec),
    '/\\ gwChanges < 1\n  /\\ gatewayBy\' = "none"',
    '/\\ FALSE\n  /\\ gatewayBy\' = "none"',
  )
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "A second panel starts beside the running one",
    expectedRules: ["OnePanel"],
    mutate: noDrops(steadyGateway(oneLaunch(off("SingleInstance")))),
  },
  {
    document,
    name: "Nessa launches the panel again while the first one is still starting",
    expectedRules: ["OnePanel"],
    mutate: noDrops(steadyGateway(oneLaunch(off("OneLaunchAtATime")))),
  },
  {
    document,
    name: "A panel from the old bundle stays linked to an updated Nessa",
    expectedRules: ["CheckedPanelIsCurrent"],
    mutate: noDrops(steadyGateway(off("StaleLeaves"))),
  },
  {
    document,
    name: "Messages to the panel are handled in any order",
    expectedRules: ["AboveMatchesSetup"],
    mutate: steadyGateway(oneLaunch(off("OrderedPipe"))),
  },
  {
    document,
    name: "The panel stays above setup after Nessa goes away",
    expectedRules: ["AboveNeedsLink"],
    mutate: noDrops(oneLaunch(off("ClearOnClose"))),
  },
  {
    document,
    name: "A panel that connects during setup is not told setup is open",
    expectedRules: ["AboveMatchesSetup"],
    mutate: off("SnapshotOnConnect"),
  },
  {
    document,
    name: "The panel starts the gateway when it finds it stopped",
    expectedRules: ["GatewayByNessa"],
    mutate: noDrops(oneLaunch(off("PanelNeverStartsGateway"))),
  },
  {
    document,
    name: "The panel runs on its own before setup is done",
    expectedRules: ["PanelAfterOffer"],
    mutate: off("PanelWaitsForSetup"),
  },
  {
    document,
    name: "A restarted Nessa's gateway startup is dropped as older by the panel's page",
    expectedRules: ["PageShowsNessasGateway"],
    mutate: noDrops(anyPanel(off("PanelNumbersStartup"))),
  },
  {
    document,
    name: "An install the panel asked for waits forever after Nessa dies",
    expectedRules: ["InstallNeverStranded"],
    mutate: off("GraceOnClose"),
  },
  {
    document,
    name: "Setup records completion without waiting for the panel to show",
    expectedRules: ["RecordedOverShownPanel"],
    mutate: noDrops(steadyGateway(oneLaunch(off("AwaitShown")))),
  },
  {
    document,
    name: "A Nessa still running after its app was replaced links the new panel",
    expectedRules: ["CheckedPanelIsCurrent"],
    mutate: noDrops(steadyGateway(oneLaunch(off("VersionCheck")))),
  },
  {
    document,
    name: "A Nessa that restarted keeps the panel an earlier one started",
    expectedRules: ["PanelCountsAsNessa"],
    mutate: noDrops(steadyGateway(off("OwnPanelOnly"))),
  },
  {
    document,
    name: "Witness: a panel in use stays linked to a Nessa that did not start it",
    expectedRules: ["Witness"],
    mutate: witness('~(connected /\\ inUse /\\ nessa = "ready" /\\ panelOf # launches)'),
  },
  {
    document,
    name: "Witness: an updated Nessa connects to the new panel, whose page shows the gateway up",
    expectedRules: ["Witness"],
    mutate: witness('~(installed = 2 /\\ connected /\\ pageGw = "up" /\\ pipe = <<>>)'),
  },
]
