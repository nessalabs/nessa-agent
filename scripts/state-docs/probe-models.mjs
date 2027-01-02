#!/usr/bin/env node
import { availableParallelism } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { probes as desktop } from "./probes/desktop.mjs"
import { probes as gateway } from "./probes/gateway-host.mjs"
import { probes as sharedDoc } from "./probes/shared-doc.mjs"
import { probes as runtime } from "./probes/runtime.mjs"
import { probes as integration } from "./probes/integration.mjs"
import { probes as macFirstLaunch } from "./probes/mac-first-launch.mjs"
import { probes as installOwnership } from "./probes/install-ownership.mjs"
import { probes as issueRequest } from "./probes/issue-request.mjs"
import { probes as turnEnd } from "./probes/turn-end.mjs"
import { probes as issuesCore } from "./probes/issues-core.mjs"
import { probes as issuesSource } from "./probes/issues-source.mjs"
import { probes as issuesDesktop } from "./probes/issues-desktop.mjs"
import { probes as decisionCall } from "./probes/decision-call.mjs"
import { probes as issuesAgents } from "./probes/issues-agents.mjs"
import { probes as createThread } from "./probes/create-thread.mjs"
import { probes as turnPosts } from "./probes/turn-posts.mjs"
import { probes as projectNotices } from "./probes/project-notices.mjs"
import { probes as issuesGithub } from "./probes/issues-github.mjs"
import { probes as projectTabs } from "./probes/project-tabs.mjs"
import { probes as projectChats } from "./probes/project-chats.mjs"
import { probes as projectTabsSplit } from "./probes/project-tabs-split.mjs"
import { probes as turnProgress } from "./probes/turn-progress.mjs"
import { probes as agentHandles } from "./probes/agent-handles.mjs"
import { probes as agentStartAndDrop } from "./probes/agent-start-and-drop.mjs"
import { probes as outsideServer } from "./probes/outside-server.mjs"
import { probes as agentSend } from "./probes/agent-send.mjs"
import { probes as turnEvents } from "./probes/turn-events.mjs"
import { probes as turnStop } from "./probes/turn-stop.mjs"
import { probes as turnGoesOn } from "./probes/turn-goes-on.mjs"
import { probes as agentStartStderr } from "./probes/agent-start-stderr.mjs"
import { probes as sdkPrivateStart } from "./probes/sdk-private-start.mjs"
import { probes as midTurnInput } from "./probes/mid-turn-input.mjs"
import { probes as publishFile } from "./probes/publish-file.mjs"
import { probes as artifactEdits } from "./probes/artifact-edits.mjs"
import { probes as pagePublish } from "./probes/page-publish.mjs"
import { probes as liveDoc } from "./probes/live-doc.mjs"
import { probes as clientCall } from "./probes/client-call.mjs"
import { probes as artifactView } from "./probes/artifact-view.mjs"
import { probes as artifactDraft } from "./probes/artifact-draft.mjs"
import { probes as composerDictation } from "./probes/composer-dictation.mjs"
import { probes as artifactAsk } from "./probes/artifact-ask.mjs"
import { probes as artifactThreadWorking } from "./probes/artifact-thread-working.mjs"
import { probes as namedFileNudge } from "./probes/named-file-nudge.mjs"
import { probes as cloudArea } from "./probes/cloud-area.mjs"
import { probes as cloudCall } from "./probes/cloud-call.mjs"
import { probes as cloudSignIn } from "./probes/cloud-sign-in.mjs"
import { probes as phoneCloudAccount } from "./probes/phone-cloud-account.mjs"
import { probes as webhookHandOver } from "./probes/webhook-hand-over.mjs"
import { probes as webhookTurn } from "./probes/webhook-turn.mjs"
import { probes as cloudSocket } from "./probes/cloud-socket.mjs"
import { probes as pageBuilders } from "./probes/page-builders.mjs"
import { probes as artifactRecents } from "./probes/artifact-recents.mjs"
import { probes as keptPages } from "./probes/kept-pages.mjs"
import { probes as artifactStore } from "./probes/artifact-store.mjs"
import { probes as libraryFolders } from "./probes/library-folders.mjs"
import { probes as chatDetails } from "./probes/chat-details.mjs"
import { probes as chatImageView } from "./probes/chat-image-view.mjs"
import { probes as dashboardTrace } from "./probes/dashboard-trace.mjs"
import { probes as changesService } from "./probes/changes-service.mjs"
import { probes as projectPlace } from "./probes/project-place.mjs"
import { probes as harnessAgentChoice } from "./probes/harness-agent-choice.mjs"
import { probes as agentSignInEvidence } from "./probes/agent-sign-in-evidence.mjs"
import { probes as agentReadinessCache } from "./probes/agent-readiness-cache.mjs"
import { probes as standardAgentSignIn } from "./probes/standard-agent-sign-in.mjs"
import { probes as signInRecovery } from "./probes/sign-in-recovery.mjs"
import { probes as retryRow } from "./probes/retry-row.mjs"
import { probes as cleanupProof } from "./probes/cleanup-proof.mjs"
import { probes as appDesktopGrants } from "./probes/app-desktop-grants.mjs"
import { probes as outsideAppKeys } from "./probes/outside-app-keys.mjs"
import { probes as appLocalCode } from "./probes/app-local-code.mjs"
import { probes as vaultGuesses } from "./probes/vault-guesses.mjs"
import { probes as vaultLocks } from "./probes/vault-locks.mjs"
import { probes as appSetupGrants } from "./probes/app-setup-grants.mjs"
import { probes as appProjectChats } from "./probes/app-project-chats.mjs"
import { probes as permissionGrantGuide } from "./probes/permission-grant-guide.mjs"
import { probes as appPackageTransfer } from "./probes/app-package-transfer.mjs"
import { probes as directoryGrants } from "./probes/directory-grants.mjs"
import { probes as groupAccess } from "./probes/group-access.mjs"
import { probes as personNames } from "./probes/person-names.mjs"
import { probes as membershipSources } from "./probes/membership-sources.mjs"
import { probes as resourceShares } from "./probes/resource-shares.mjs"
import { probes as guestSession } from "./probes/guest-session.mjs"
import { probes as orgAttest } from "./probes/org-attest.mjs"
import { probes as guestBridge } from "./probes/guest-bridge.mjs"
import { probes as conversationStoreReset } from "./probes/conversation-store-reset.mjs"
import { probes as remoteHost } from "./probes/remote-host.mjs"
import { probes as sshWeb } from "./probes/ssh-web.mjs"
import { probes as hostBundle } from "./probes/host-bundle.mjs"
import { probes as cloudBoxInstall } from "./probes/cloud-box-install.mjs"
import { probes as cloudBoxMachine } from "./probes/cloud-box-machine.mjs"
import { probes as awayPlace } from "./probes/away-place.mjs"
import { probes as ownCopies } from "./probes/own-copies.mjs"
import { probes as placeByItself } from "./probes/place-by-itself.mjs"
import { probes as threadPlaces } from "./probes/thread-places.mjs"
import { probes as projectTools } from "./probes/project-tools.mjs"
import { probes as removedCopies } from "./probes/removed-copies.mjs"
import { probes as oldWorktrees } from "./probes/old-worktrees.mjs"
import { probes as sharedFiles } from "./probes/shared-files.mjs"
import { probes as worktreeSetup } from "./probes/worktree-setup.mjs"
import { probes as chatWork } from "./probes/chat-work.mjs"
import { probes as chatWorkCombine } from "./probes/chat-work-combine.mjs"
import { probes as turnChanges } from "./probes/turn-changes.mjs"
import { probes as worktreeDatabases } from "./probes/worktree-databases.mjs"
import { probes as setBackDatabase } from "./probes/set-back-database.mjs"
import { probes as worktreeServerDatabases } from "./probes/worktree-server-databases.mjs"
import { probes as chatBaseChoice } from "./probes/chat-base-choice.mjs"
import { probes as chatWorkCard } from "./probes/chat-work-card.mjs"
import { probes as runApp } from "./probes/run-app.mjs"
import { probes as chatMove } from "./probes/chat-move.mjs"
import { probes as linkedFolder } from "./probes/linked-folder.mjs"
import { probes as awayThread } from "./probes/away-thread.mjs"
import { probes as browserTabPreview } from "./probes/browser-tab-preview.mjs"
import { probes as browserPageCover } from "./probes/browser-page-cover.mjs"
import { probes as projectTabPlaces } from "./probes/project-tab-places.mjs"
import { probes as browserProfile } from "./probes/browser-profile.mjs"
import { probes as browserBridgeGrant } from "./probes/browser-bridge-grant.mjs"
import { probes as browserBridgeEffect } from "./probes/browser-bridge-effect.mjs"
import { probes as browserEveryday } from "./probes/browser-everyday.mjs"
import { probes as browserCookieHelper } from "./probes/browser-cookie-helper.mjs"
import { probes as browserCookieSet } from "./probes/browser-cookie-set.mjs"
import { probes as placesScreen } from "./probes/places-screen.mjs"
import { probes as desktopCatalogFollow } from "./probes/desktop-catalog-follow.mjs"
import { probes as decisionReads } from "./probes/decision-reads.mjs"
import { probes as decisionAnswerHold } from "./probes/decision-answer-hold.mjs"
import { probes as orgOfferKeeper } from "./probes/org-offer-keeper.mjs"
import { probes as teammateReach } from "./probes/teammate-reach.mjs"
import { probes as sharedReach } from "./probes/shared-reach.mjs"
import { probes as evalWorld } from "./probes/eval-world.mjs"
import { probes as simClock } from "./probes/sim-clock.mjs"
import { probes as simClockControl } from "./probes/sim-clock-control.mjs"
import { probes as faultProxy } from "./probes/fault-proxy.mjs"
import { probes as personClients } from "./probes/person-clients.mjs"
import { probes as shrinkLoop } from "./probes/shrink-loop.mjs"
import { probes as evalPair } from "./probes/eval-pair.mjs"
import { probes as evalHosted } from "./probes/eval-hosted.mjs"
import { probes as evalCells } from "./probes/eval-cells.mjs"
import { probes as evalSandbox } from "./probes/eval-sandbox.mjs"
import { probes as swarmAccess } from "./probes/swarm-access.mjs"
import { probes as swarmDelivery } from "./probes/swarm-delivery.mjs"
import { probes as teamOwners } from "./probes/team-owners.mjs"
import { probes as shareDialog } from "./probes/share-dialog.mjs"
import { probes as projectServices } from "./probes/project-services.mjs"
import { probes as foundServers } from "./probes/found-servers.mjs"
import { probes as chatSecrets } from "./probes/chat-secrets.mjs"
import { probes as sharedWithYou } from "./probes/shared-with-you.mjs"
import { probes as libraryFeed } from "./probes/library-feed.mjs"
import { probes as sharedProject } from "./probes/shared-project.mjs"
import { probes as teamMembers } from "./probes/team-members.mjs"
import { probes as teamChatProfile } from "./probes/team-chat-profile.mjs"
import { probes as deploymentLeader } from "./probes/deployment-leader.mjs"
import { probes as hostedSignIn } from "./probes/hosted-sign-in.mjs"
import { probes as hostedTokenHolder } from "./probes/hosted-token-holder.mjs"
import { probes as leaderRelay } from "./probes/leader-relay.mjs"
import { probes as sandboxTurn } from "./probes/sandbox-turn.mjs"
import { probes as egressLedgerHold } from "./probes/egress-ledger-hold.mjs"
import { probes as budgetExhausted } from "./probes/budget-exhausted.mjs"
import { probes as modelAccountKeys } from "./probes/model-account-keys.mjs"
import { probes as agentAccounts } from "./probes/agent-accounts.mjs"
import { probes as follow } from "./probes/follow.mjs"
import { probes as antigravityLimit } from "./probes/antigravity-limit.mjs"
import { probes as conversationAccount } from "./probes/conversation-account.mjs"
import { probes as modelChangeSettle } from "./probes/model-change-settle.mjs"
import { probes as agentAccountSignIn } from "./probes/agent-account-sign-in.mjs"
import { probes as agentAccountKeys } from "./probes/agent-account-keys.mjs"
import { probes as accountIntroducedPhone } from "./probes/account-introduced-phone.mjs"
import { probes as signInDoor } from "./probes/sign-in-door.mjs"
import { probes as admissionAnswers } from "./probes/admission-answers.mjs"
import { probes as connectionWork } from "./probes/connection-work.mjs"
import { probes as gatewayCall } from "./probes/gateway-call.mjs"
import { probes as githubInstallationTokens } from "./probes/github-installation-tokens.mjs"
import { probes as githubAppRegistration } from "./probes/github-app-registration.mjs"
import { probes as deploymentSecrets } from "./probes/deployment-secrets.mjs"
import { probes as modelEgress } from "./probes/model-egress.mjs"
import { probes as connectorRefresh } from "./probes/connector-refresh.mjs"
import { probes as teamProfile } from "./probes/team-profile.mjs"
import { probes as sandboxController } from "./probes/sandbox-controller.mjs"
import { probes as sandboxLifecycle } from "./probes/sandbox-lifecycle.mjs"
import { probes as sandboxLostLease } from "./probes/sandbox-lost-lease.mjs"
import { probes as sandboxEgressRefresh } from "./probes/sandbox-egress-refresh.mjs"
import { probes as sandboxMcpChannels } from "./probes/sandbox-mcp-channels.mjs"
import { probes as sandboxBoatKey } from "./probes/sandbox-boat-key.mjs"
import { probes as sandboxEc2Key } from "./probes/sandbox-ec2-key.mjs"
import { probes as awsTeamGatewaySetup } from "./probes/aws-team-gateway-setup.mjs"
import { probes as sandboxProviderKey } from "./probes/sandbox-provider-key.mjs"
import { probes as providerCutover } from "./probes/provider-cutover.mjs"
import { probes as sandboxRunner } from "./probes/sandbox-runner.mjs"
import { probes as sandboxRuns } from "./probes/sandbox-runs.mjs"
import { probes as hostedRestore } from "./probes/hosted-restore.mjs"
import { probes as costLimits } from "./probes/cost-limits.mjs"
import { probes as decisionSettlement } from "./probes/decision-settlement.mjs"
import { probes as agentView } from "./probes/agent-view.mjs"
import { probes as cardText } from "./probes/card-text.mjs"
import { probes as typeWhereAsked } from "./probes/type-where-asked.mjs"
import { probes as clickWhenAsked } from "./probes/click-when-asked.mjs"
import { probes as viewTimer } from "./probes/view-timer.mjs"
import { probes as messageEdit } from "./probes/message-edit.mjs"
import { probes as pullChecksCard } from "./probes/pull-checks-card.mjs"
import { probes as panelPageWatch } from "./probes/panel-page-watch.mjs"
import { probes as decisionExplain } from "./probes/decision-explain.mjs"
import { probes as decisionTenets } from "./probes/decision-tenets.mjs"
import { probes as usageReconcile } from "./probes/usage-reconcile.mjs"
import { probes as cellRouting } from "./probes/cell-routing.mjs"
import { probes as tenancyRow } from "./probes/tenancy-row.mjs"
import { probes as deploymentHost } from "./probes/deployment-host.mjs"
import { probes as followList } from "./probes/follow-list.mjs"
import { probes as followView } from "./probes/follow-view.mjs"
import { probes as saveTakeover } from "./probes/save-takeover.mjs"
import { probes as enterpriseOrgSet } from "./probes/org-set.mjs"
import { probes as enterpriseView } from "./probes/view.mjs"
import { probes as enterpriseOrgPublication } from "./probes/org-publication.mjs"
import { probes as enterpriseOfferDelivery } from "./probes/offer-delivery.mjs"
import { probes as enterpriseAuthorityUnderFaults } from "./probes/authority-under-faults.mjs"
import { probes as enterprisePersonLifecycle } from "./probes/person-lifecycle.mjs"
import { probes as enterpriseVisitorSession } from "./probes/visitor-session.mjs"
import { probes as enterpriseVisitorConnection } from "./probes/visitor-connection.mjs"
import { probes as enterpriseCrossOrgShare } from "./probes/cross-org-share.mjs"
import { probes as enterpriseAuthorityStoreWrite } from "./probes/authority-store-write.mjs"
import { probes as enterpriseLeaveCarry } from "./probes/leave-carry.mjs"
import { probes as enterpriseOrgLinkLeave } from "./probes/org-link-leave.mjs"
import { probes as enterpriseJoinStanding } from "./probes/join-standing.mjs"
import { probes as enterpriseAuthorityKeyRotation } from "./probes/authority-key-rotation.mjs"
import { probes as enterpriseAuthorityRotationAudit } from "./probes/authority-rotation-audit.mjs"
import { probes as enterpriseAuthorityLeaveFinish } from "./probes/authority-leave-finish.mjs"
import { probes as enterpriseDirectoryPaging } from "./probes/directory-paging.mjs"
import { probes as enterpriseDirectoryRenames } from "./probes/directory-renames.mjs"
import { probes as enterpriseCallerProof } from "./probes/caller-proof.mjs"
import { probes as enterpriseIdentityLift } from "./probes/identity-lift.mjs"
import { probes as enterpriseOfOneRestart } from "./probes/of-one-restart.mjs"
import { probes as enterprisePersonFacts } from "./probes/person-facts.mjs"
import { probes as enterpriseSignInCatchUp } from "./probes/sign-in-catch-up.mjs"
import { probes as enterpriseVisitorPr1 } from "./probes/visitor-pr1.mjs"
import { probes as agentRuntimes } from "./probes/agent-runtimes.mjs"
import { probes as desktopAgentRuntimes } from "./probes/desktop-agent-runtimes.mjs"
import { probes as desktopAgentEnable } from "./probes/desktop-agent-enable.mjs"
import { probes as desktopFailureToasts } from "./probes/desktop-failure-toasts.mjs"
import { probes as narrowRules } from "./probes/narrow-rules.mjs"
import { probes as ownCalls } from "./probes/own-calls.mjs"
import { probes as panelPermissionQuestion } from "./probes/panel-permission-question.mjs"
import { probes as menuBarPanelApp } from "./probes/menu-bar-panel-app.mjs"
import { probes as threadKey } from "./probes/thread-key.mjs"

const probes = [
  ...desktop,
  ...gateway,
  ...sharedDoc,
  ...runtime,
  ...integration,
  ...macFirstLaunch,
  ...installOwnership,
  ...issueRequest,
  ...turnEnd,
  ...issuesCore,
  ...issuesSource,
  ...issuesDesktop,
  ...decisionCall,
  ...issuesAgents,
  ...createThread,
  ...turnPosts,
  ...projectNotices,
  ...issuesGithub,
  ...projectTabs,
  ...projectChats,
  ...projectTabsSplit,
  ...turnProgress,
  ...agentHandles,
  ...agentStartAndDrop,
  ...outsideServer,
  ...agentSend,
  ...turnEvents,
  ...turnStop,
  ...turnGoesOn,
  ...agentStartStderr,
  ...sdkPrivateStart,
  ...midTurnInput,
  ...publishFile,
  ...artifactEdits,
  ...pagePublish,
  ...liveDoc,
  ...clientCall,
  ...artifactView,
  ...artifactDraft,
  ...composerDictation,
  ...artifactAsk,
  ...artifactThreadWorking,
  ...namedFileNudge,
  ...artifactRecents,
  ...keptPages,
  ...cloudArea,
  ...cloudCall,
  ...cloudSignIn,
  ...phoneCloudAccount,
  ...webhookHandOver,
  ...webhookTurn,
  ...cloudSocket,
  ...pageBuilders,
  ...artifactStore,
  ...libraryFolders,
  ...chatDetails,
  ...chatImageView,
  ...dashboardTrace,
  ...changesService,
  ...projectPlace,
  ...harnessAgentChoice,
  ...agentSignInEvidence,
  ...agentReadinessCache,
  ...standardAgentSignIn,
  ...signInRecovery,
  ...retryRow,
  ...cleanupProof,
  ...appDesktopGrants,
  ...outsideAppKeys,
  ...appLocalCode,
  ...vaultGuesses,
  ...vaultLocks,
  ...appSetupGrants,
  ...appProjectChats,
  ...permissionGrantGuide,
  ...appPackageTransfer,
  ...directoryGrants,
  ...groupAccess,
  ...resourceShares,
  ...guestSession,
  ...orgAttest,
  ...guestBridge,
  ...conversationStoreReset,
  ...remoteHost,
  ...sshWeb,
  ...hostBundle,
  ...cloudBoxInstall,
  ...cloudBoxMachine,
  ...awayPlace,
  ...ownCopies,
  ...placeByItself,
  ...threadPlaces,
  ...projectTools,
  ...removedCopies,
  ...oldWorktrees,
  ...sharedFiles,
  ...worktreeSetup,
  ...chatWork,
  ...chatWorkCombine,
  ...turnChanges,
  ...worktreeDatabases,
  ...setBackDatabase,
  ...worktreeServerDatabases,
  ...chatBaseChoice,
  ...chatWorkCard,
  ...runApp,
  ...chatMove,
  ...linkedFolder,
  ...awayThread,
  ...threadKey,
  ...browserTabPreview,
  ...browserPageCover,
  ...projectTabPlaces,
  ...browserProfile,
  ...browserBridgeGrant,
  ...browserBridgeEffect,
  ...browserEveryday,
  ...browserCookieHelper,
  ...browserCookieSet,
  ...placesScreen,
  ...desktopCatalogFollow,
  ...decisionReads,
  ...decisionAnswerHold,
  ...orgOfferKeeper,
  ...teammateReach,
  ...sharedReach,
  ...evalWorld,
  ...simClock,
  ...simClockControl,
  ...faultProxy,
  ...personClients,
  ...shrinkLoop,
  ...evalPair,
  ...evalHosted,
  ...evalCells,
  ...evalSandbox,
  ...swarmAccess,
  ...swarmDelivery,
  ...teamOwners,
  ...shareDialog,
  ...projectServices,
  ...foundServers,
  ...chatSecrets,
  ...sharedWithYou,
  ...libraryFeed,
  ...sharedProject,
  ...teamMembers,
  ...teamChatProfile,
  ...deploymentLeader,
  ...hostedSignIn,
  ...hostedTokenHolder,
  ...leaderRelay,
  ...sandboxTurn,
  ...egressLedgerHold,
  ...budgetExhausted,
  ...modelAccountKeys,
  ...agentAccounts,
  ...antigravityLimit,
  ...follow,
  ...conversationAccount,
  ...modelChangeSettle,
  ...agentAccountSignIn,
  ...agentAccountKeys,
  ...accountIntroducedPhone,
  ...signInDoor,
  ...admissionAnswers,
  ...connectionWork,
  ...gatewayCall,
  ...githubInstallationTokens,
  ...githubAppRegistration,
  ...deploymentSecrets,
  ...modelEgress,
  ...connectorRefresh,
  ...teamProfile,
  ...sandboxController,
  ...sandboxLifecycle,
  ...sandboxLostLease,
  ...sandboxEgressRefresh,
  ...sandboxMcpChannels,
  ...sandboxBoatKey,
  ...sandboxEc2Key,
  ...awsTeamGatewaySetup,
  ...sandboxProviderKey,
  ...providerCutover,
  ...sandboxRunner,
  ...sandboxRuns,
  ...hostedRestore,
  ...costLimits,
  ...decisionSettlement,
  ...agentView,
  ...cardText,
  ...typeWhereAsked,
  ...clickWhenAsked,
  ...viewTimer,
  ...messageEdit,
  ...pullChecksCard,
  ...panelPageWatch,
  ...decisionExplain,
  ...decisionTenets,
  ...usageReconcile,
  ...cellRouting,
  ...tenancyRow,
  ...deploymentHost,
  ...followList,
  ...followView,
  ...saveTakeover,
  ...personNames,
  ...membershipSources,
  ...enterpriseOrgSet,
  ...enterpriseView,
  ...enterpriseOrgPublication,
  ...enterpriseOfferDelivery,
  ...enterpriseAuthorityUnderFaults,
  ...enterprisePersonLifecycle,
  ...enterpriseVisitorSession,
  ...enterpriseVisitorConnection,
  ...enterpriseCrossOrgShare,
  ...enterpriseAuthorityStoreWrite,
  ...enterpriseLeaveCarry,
  ...enterpriseOrgLinkLeave,
  ...enterpriseJoinStanding,
  ...enterpriseAuthorityKeyRotation,
  ...enterpriseAuthorityRotationAudit,
  ...enterpriseAuthorityLeaveFinish,
  ...enterpriseDirectoryPaging,
  ...enterpriseDirectoryRenames,
  ...enterpriseCallerProof,
  ...enterpriseIdentityLift,
  ...enterpriseOfOneRestart,
  ...enterprisePersonFacts,
  ...enterpriseSignInCatchUp,
  ...enterpriseVisitorPr1,
  ...agentRuntimes,
  ...desktopAgentRuntimes,
  ...desktopAgentEnable,
  ...desktopFailureToasts,
  ...menuBarPanelApp,
  ...narrowRules,
  ...ownCalls,
  ...panelPermissionQuestion,
]
const USAGE =
  "node scripts/state-docs/probe-models.mjs [--install] [--jobs=<n>] [--registered | --page=<id>...]"

export function defaultConcurrency(parallelism = availableParallelism()) {
  return Math.max(1, Math.min(4, parallelism))
}

export function isTransientTlcFailure(run) {
  if (run?.state !== "failed") return false
  const message = typeof run.message === "string" ? run.message : ""
  return (
    message.includes("exit code 150") ||
    message.includes("*** Abort messages:") ||
    message.includes("Unable to create NamedInputStream in toIStream method")
  )
}

const TRANSIENT_TLC_RETRIES = 3

export async function runWithTransientRetry(check, signal) {
  let run = await check(signal)
  for (let attempt = 0; attempt < TRANSIENT_TLC_RETRIES; attempt += 1) {
    if (signal.aborted || !isTransientTlcFailure(run)) break
    run = await check(signal)
  }
  return run
}

export function parseProbeArgs(argv, fallbackJobs = defaultConcurrency()) {
  let install = false
  let registered = false
  let jobs
  const requested = new Set()
  const selectPage = /^--page=([a-z0-9]+(?:-[a-z0-9]+)*)$/
  const positiveInt = /^[1-9]\d*$/
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i]
    if (arg === "--install") {
      if (install) return null
      install = true
      continue
    }
    if (arg === "--registered") {
      if (registered) return null
      registered = true
      continue
    }
    if (arg === "--jobs") {
      if (jobs !== undefined || i + 1 >= argv.length) return null
      const next = argv[i + 1]
      if (!positiveInt.test(next)) return null
      jobs = Number(next)
      i += 1
      continue
    }
    if (arg.startsWith("--jobs=")) {
      const value = arg.slice("--jobs=".length)
      if (jobs !== undefined || !positiveInt.test(value)) return null
      jobs = Number(value)
      continue
    }
    const match = arg.match(selectPage)
    if (!match || requested.has(match[1])) return null
    requested.add(match[1])
  }
  if (registered && requested.size > 0) return null
  return {
    install,
    registered,
    jobs: jobs ?? fallbackJobs,
    requested,
  }
}

export async function runBounded(items, limit, signal, work) {
  if (items.length === 0) return []
  const workers = Math.max(1, Math.min(limit, items.length))
  const slots = new Array(items.length)
  const completed = new Array(items.length).fill(false)
  let next = 0
  const worker = async () => {
    while (!signal.aborted) {
      const index = next
      next += 1
      if (index >= items.length) return
      slots[index] = await work(items[index], index)
      completed[index] = true
    }
  }
  await Promise.all(Array.from({ length: workers }, worker))
  return slots.filter((_, index) => completed[index])
}

export function pickBaselineFailure(baselineRuns) {
  return (
    baselineRuns.find((entry) => entry.state === "broke") ??
    baselineRuns.find(
      (entry) => entry.state !== "passed" && entry.state !== "cancelled",
    ) ??
    baselineRuns.find((entry) => entry.state !== "passed")
  )
}

async function main() {
  const parsed = parseProbeArgs(process.argv.slice(2))
  if (!parsed) {
    process.exitCode = 2
    return {
      ok: false,
      error: "invalid-arguments",
      usage: USAGE,
    }
  }
  const { install, registered, jobs } = parsed
  const requested = registered
    ? new Set(probes.map((probe) => probe.document))
    : parsed.requested
  if (!process.env.NESSA_DOCS_ROOT) {
    process.exitCode = 2
    return {
      ok: false,
      error: "renderer-required",
      message:
        "Set NESSA_DOCS_ROOT to a built Nessa Docs checkout; see scripts/state-docs/README.md.",
    }
  }
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..")
  const moduleAt = (path) =>
    import(
      pathToFileURL(join(resolve(process.env.NESSA_DOCS_ROOT), "dist/server", path)).href
    )
  const [
    { loadCatalog },
    { nodeRepositoryFiles },
    { createCheckerCache },
    { createModelCheckService },
  ] = await Promise.all([
    moduleAt("server/catalog.js"),
    moduleAt("server/files.js"),
    moduleAt("server/model-check/cache.js"),
    moduleAt("server/model-check/service.js"),
  ])
  const files = nodeRepositoryFiles()
  const catalog = await loadCatalog(files, root)
  if (!catalog.rootId || catalog.issues.some((issue) => issue.severity === "error")) {
    process.exitCode = 1
    return { ok: false, error: "invalid-catalog", issues: catalog.issues }
  }
  const linked = new Map([...catalog.documents].filter(([, page]) => page.summary.model))
  const unknownPages = [...requested].filter((id) => !linked.has(id))
  if (unknownPages.length) {
    process.exitCode = 2
    return { ok: false, error: "unknown-model-pages", pages: unknownPages }
  }
  const models = new Map(
    [...linked].filter(([id]) => !requested.size || requested.has(id)),
  )
  const named = new Set(probes.map((probe) => probe.document))
  const missing = [...models.keys()].filter((id) => !named.has(id))
  const unknown = [...named].filter((id) => !linked.has(id))
  if (missing.length || unknown.length) {
    process.exitCode = 1
    return { ok: false, error: "probe-coverage", missing, unknown }
  }
  const checker = createCheckerCache()
  const abort = new AbortController()
  const cancel = () => abort.abort()
  process.once("SIGINT", cancel)
  process.once("SIGTERM", cancel)
  const status = install ? await checker.install(abort.signal) : await checker.status()
  if (status.state !== "ready") {
    process.exitCode = 2
    return { ok: false, checker: status }
  }
  try {
    const service = createModelCheckService({
      files,
      loadCatalog: (path) => loadCatalog(files, path),
      runtime: () => checker.runtime(),
      status: () => checker.status(),
      install: (signal) => checker.install(signal),
    })
    const inputs = new Map()
    for (const [id, page] of models) {
      const model = page.summary.model
      const boundary = join(root, "docs/state")
      const [spec, config] = await Promise.all([
        files.readText(join(boundary, model.spec), 1024 * 1024, boundary),
        files.readText(join(boundary, model.config), 1024 * 1024, boundary),
      ])
      if (spec.kind !== "text" || config.kind !== "text")
        throw new Error(`Model files unreadable for ${id}`)
      inputs.set(id, {
        spec: spec.text,
        config: config.text,
        steps: model.steps,
        nodeIds: [],
        sourceRevision: page.summary.sourceRevision,
        configPath: model.config,
      })
    }
    const baselineAbort = new AbortController()
    const onParentAbort = () => baselineAbort.abort()
    if (abort.signal.aborted) {
      baselineAbort.abort()
    } else {
      abort.signal.addEventListener("abort", onParentAbort, { once: true })
    }
    let baselineRuns
    try {
      baselineRuns = await runBounded(
        [...inputs.entries()],
        jobs,
        baselineAbort.signal,
        async ([id, input]) => {
          const run = await runWithTransientRetry(
            (sig) => service.checkText(input, sig),
            baselineAbort.signal,
          )
          if (run.state === "passed") {
            process.stderr.write(`baseline ${id}: passed\n`)
          } else {
            baselineAbort.abort()
          }
          return {
            document: id,
            state: run.state,
            states: run.result?.states,
            modelDigest: run.result?.modelDigest,
            held: run.result?.held,
            message: run.message,
          }
        },
      )
    } finally {
      abort.signal.removeEventListener("abort", onParentAbort)
    }
    const baselines = baselineRuns.map(({ message: _message, ...entry }) => entry)
    const failedBaseline = pickBaselineFailure(baselineRuns)
    if (failedBaseline || baselineRuns.length !== inputs.size) {
      process.exitCode = failedBaseline?.state === "broke" ? 1 : 2
      return {
        ok: false,
        error: "baseline-did-not-pass",
        baselines,
        message: failedBaseline?.message ?? "Baseline checks were interrupted",
      }
    }
    const selected = probes.filter((probe) => models.has(probe.document))
    const results = await runBounded(selected, jobs, abort.signal, async (probe) => {
      let result
      try {
        const input = inputs.get(probe.document)
        const spec = probe.mutate(input.spec)
        if (spec === input.spec) {
          throw new Error("The probe did not change its expected source guard")
        }
        const run = await runWithTransientRetry(
          (sig) => service.checkText({ ...input, spec }, sig),
          abort.signal,
        )
        const broke = run.result?.broke.map((item) => item.rule) ?? []
        const ok =
          run.state === "broke" &&
          run.result.unchecked.length === 0 &&
          probe.expectedRules.length > 0 &&
          probe.expectedRules.every((rule) => broke.includes(rule))
        result = {
          document: probe.document,
          name: probe.name,
          ok,
          state: run.state,
          expected: probe.expectedRules,
          broke,
          unchecked: run.result?.unchecked ?? [],
          ...(requested.size ? { counterexamples: run.result?.broke ?? [] } : {}),
          ...(ok ? {} : { message: run.message }),
        }
      } catch (error) {
        result = {
          document: probe.document,
          name: probe.name,
          ok: false,
          message: error instanceof Error ? error.message : String(error),
        }
      }
      process.stderr.write(
        `${result.ok ? "caught" : "FAIL"} ${probe.document}: ${probe.name}\n`,
      )
      return result
    })
    const ok = results.length === selected.length && results.every((result) => result.ok)
    process.exitCode = ok ? 0 : abort.signal.aborted ? 2 : 1
    return {
      ok,
      checker: status.version,
      date: new Date().toISOString(),
      models: models.size,
      baselines,
      probes: selected.length,
      completed: results.length,
      results,
    }
  } finally {
    process.removeListener("SIGINT", cancel)
    process.removeListener("SIGTERM", cancel)
  }
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  try {
    process.stdout.write(`${JSON.stringify(await main())}\n`)
  } catch (error) {
    process.exitCode = 2
    process.stdout.write(
      `${JSON.stringify({ ok: false, error: "probe-unavailable", message: error instanceof Error ? error.message : String(error) })}\n`,
    )
  }
}
