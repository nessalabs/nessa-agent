/* eslint-disable */
/* Generated from protocol/product/manifest.json and names.json. Do not edit. */
export const areaProductGroups = {
  connection: {
    get: "connection.get",
    refresh: "connection.refresh",
    getGatewayHealth: "gateway.getHealth",
    getGatewayReach: "gateway.getReach",
    getGatewayActivity: "gateway.getActivity",
    drainGateway: "gateway.drain",
    reopenGateway: "gateway.reopen",
    setGatewayAutoContinue: "gateway.setAutoContinue",
  },
  window: {
    openTab: "window.openTab",
    show: "window.show",
    publish: "window.publish",
    answer: "window.answer",
    get: "window.get",
    arrange: "window.arrange",
    closePane: "window.closePane",
    openPreview: "previews.open",
    openTerminal: "terminals.open",
    listTerminals: "terminals.list",
    attachTerminal: "terminals.attach",
    focusTerminal: "terminals.focus",
    fitTerminal: "terminals.fit",
    detachTerminal: "terminals.detach",
    writeTerminal: "terminals.write",
    getTerminalHistory: "terminals.getHistory",
    getTerminalText: "terminals.getText",
    closeTerminal: "terminals.close",
    renameTerminal: "terminals.rename",
    getTerminalResumeSettings: "terminals.getResumeSettings",
    setTerminalResumeSettings: "terminals.setResumeSettings",
    deleteSavedTerminal: "terminals.deleteSaved",
    requestLocalPage: "localPages.request",
    readLocalPage: "localPages.read",
    publishBrowserPages: "window.publishBrowserPages",
    listBrowserPages: "browserPages.list",
  },
} as const
export const areaPluginGroups = {
  connection: {
    get: "connection.get",
    getGatewayHealth: "gateway.getHealth",
    getGatewayReach: "gateway.getReach",
    getGatewayActivity: "gateway.getActivity",
  },
  window: {
    openTab: "window.openTab",
    show: "window.show",
    get: "window.get",
    arrange: "window.arrange",
    closePane: "window.closePane",
    openTerminal: "terminals.open",
    listTerminals: "terminals.list",
    writeTerminal: "terminals.write",
    getTerminalText: "terminals.getText",
    closeTerminal: "terminals.close",
    renameTerminal: "terminals.rename",
  },
} as const
export const areaPluginFollows = {} as const
export const areaInternalMethods = {
  "connection.authenticate": "handshake",
  "follows.stop": "following",
} as const
