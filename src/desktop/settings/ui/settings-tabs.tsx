import type { ComponentType } from "react"
import type { SettingsCategoryId } from "../model/settings-catalogue"
import { AboutTab } from "./about-tab"
import { AccountsTab } from "./accounts-tab"
import { AdvancedTab } from "./advanced-tab"
import { AgentRuntimesTab } from "./agent-runtimes-tab"
import { AppearanceTab } from "./appearance-tab"
import { BrowserTab } from "./browser-settings"
import { ChatTab } from "./chat-tab"
import { DefinitionsTab } from "../definitions/ui/definitions-tab"
import { EnterpriseTab } from "../enterprise/ui/enterprise-tab"
import { IntegrationsTab } from "./integrations-tab"
import { DevicesTab } from "./devices-tab"
import { OrganizationTab } from "./organization-tab"
import { PeopleTab } from "./people-tab"
import { PluginsTab } from "./plugins-tab"
import { PrivacyTab } from "./privacy-tab"
import { SecurityTab } from "./security-tab"
import { SpacesTab } from "./spaces-tab"
import { TeamsTab } from "./teams-tab"
import { TerminalResumeRows } from "./terminal-resume-rows"
import { ToolsTab } from "./tools-tab"
import { UsageTab } from "./usage-tab"
import { WebhooksTab } from "./webhooks-tab"
import { WorkspaceTab } from "./workspace-tab"

export const settingsCategoryPages: Record<SettingsCategoryId, ComponentType> = {
  appearance: AppearanceTab,
  workspace: WorkspaceTab,
  chat: ChatTab,
  definitions: DefinitionsTab,
  tools: ToolsTab,
  plugins: PluginsTab,
  terminal: TerminalResumeRows,
  browser: BrowserTab,
  accounts: AccountsTab,
  security: SecurityTab,
  devices: DevicesTab,
  spaces: SpacesTab,
  privacy: PrivacyTab,
  advanced: AdvancedTab,
  about: AboutTab,
  agents: AgentRuntimesTab,
  integrations: IntegrationsTab,
  webhooks: WebhooksTab,
  people: PeopleTab,
  teams: TeamsTab,
  organization: OrganizationTab,
  enterprise: EnterpriseTab,
  usage: UsageTab,
}
