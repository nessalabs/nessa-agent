#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{Method, NoParams, ProductLane, TimeLimit};

use crate::shapes;

pub mod names {
    pub const NESSA_CLOUD_STATUS: &str = "nessaCloud.status";
    pub const NESSA_CLOUD_SIGN_IN: &str = "nessaCloud.signIn";
    pub const NESSA_CLOUD_CANCEL_SIGN_IN: &str = "nessaCloud.cancelSignIn";
    pub const NESSA_CLOUD_DISCONNECT: &str = "nessaCloud.disconnect";
    pub const NESSA_CLOUD_HOOKS_LIST: &str = "nessaCloudHooks.list";
    pub const NESSA_CLOUD_HOOKS_CREATE: &str = "nessaCloudHooks.create";
    pub const NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET: &str = "nessaCloudHooks.setSigningSecret";
    pub const NESSA_CLOUD_HOOKS_REVOKE: &str = "nessaCloudHooks.revoke";
    pub const NESSA_CLOUD_HOOKS_DEAD_LETTERS: &str = "nessaCloudHooks.deadLetters";
    pub const NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER: &str = "nessaCloudHooks.dismissDeadLetter";
    pub const DOC_JOIN: &str = "doc.join";
    pub const DOC_KEEP: &str = "doc.keep";
    pub const DOC_PERSON_KEY: &str = "doc.personKey";
    pub const DOC_PART: &str = "doc.part";
    pub const DOC_CHANGE: &str = "doc.change";
    pub const DOC_PRESENCE: &str = "doc.presence";
    pub const DOC_DONE: &str = "doc.done";
    pub const DOC_LEAVE: &str = "doc.leave";
    pub const PAGE_LIST: &str = "page.list";
    pub const PAGE_FIND: &str = "page.find";
    pub const PAGE_READ: &str = "page.read";
    pub const PAGE_RELEASES: &str = "page.releases";
    pub const PAGE_SAVES: &str = "page.saves";
    pub const PAGE_VISITS: &str = "page.visits";
    pub const PAGE_PUBLISH: &str = "page.publish";
    pub const PAGE_RESTORE: &str = "page.restore";
    pub const PAGE_RESTORE_SAVE: &str = "page.restoreSave";
    pub const PAGE_SET_ACCESS: &str = "page.setAccess";
    pub const PAGE_REPLACE_LINK: &str = "page.replaceLink";
    pub const PAGE_SET_OPTIONS: &str = "page.setOptions";
    pub const PAGE_SET_LIVE: &str = "page.setLive";
    pub const PAGE_SET_SERVER_UNLOCK: &str = "page.setServerUnlock";
    pub const PAGE_TAKE_DOWN: &str = "page.takeDown";
    pub const PAGE_DELETE: &str = "page.delete";
    pub const PAGE_INVITE: &str = "page.invite";
    pub const PAGE_SET_ROLE: &str = "page.setRole";
    pub const PAGE_REMOVE_PERSON: &str = "page.removePerson";
    pub const PAGE_PUBLISH_DRAFT: &str = "page.publishDraft";
    pub const PAGE_CLOSE_DRAFT: &str = "page.closeDraft";
    pub const PAGE_PEOPLE: &str = "page.people";
    pub const PAGE_COPY: &str = "page.copy";
    pub const PAGE_CHECK_OUT: &str = "page.checkOut";
    pub const PAGE_STANDING: &str = "page.standing";
    pub const COPIES_STATUS: &str = "copies.status";
    pub const COPIES_SET: &str = "copies.set";
    pub const COPIES_SET_ARTIFACT: &str = "copies.setArtifact";
    pub const COPIES_COMPUTERS: &str = "copies.computers";
    pub const COPIES_LIST: &str = "copies.list";
    pub const COPIES_FIND: &str = "copies.find";
    pub const COPIES_READ: &str = "copies.read";
    pub const ACCOUNT_KEY_STATUS: &str = "accountKey.status";
    pub const ACCOUNT_KEY_CREATE: &str = "accountKey.create";
    pub const ACCOUNT_KEY_REQUEST_APPROVAL: &str = "accountKey.requestApproval";
    pub const ACCOUNT_KEY_CONFIRM_REQUEST: &str = "accountKey.confirmRequest";
    pub const ACCOUNT_KEY_CANCEL_REQUEST: &str = "accountKey.cancelRequest";
    pub const ACCOUNT_KEY_APPROVALS: &str = "accountKey.approvals";
    pub const ACCOUNT_KEY_APPROVE: &str = "accountKey.approve";
    pub const ACCOUNT_KEY_DENY: &str = "accountKey.deny";
    pub const ACCOUNT_KEY_RECOVER: &str = "accountKey.recover";
    pub const ACCOUNT_KEY_DEVICES: &str = "accountKey.devices";
    pub const ACCOUNT_KEY_REMOVE_DEVICE: &str = "accountKey.removeDevice";
    pub const ACCOUNT_KEY_SIGN_OUT_DEVICE: &str = "accountKey.signOutDevice";
    pub const ACCOUNT_KEY_REPLACE_CODE: &str = "accountKey.replaceCode";
    pub const ACCOUNT_KEY_ACCEPT_REPLACED: &str = "accountKey.acceptReplaced";
    pub const ACCOUNT_KEY_SET_SERVER_ACCESS: &str = "accountKey.setServerAccess";
    pub const ACCOUNT_KEY_UNLOCKS: &str = "accountKey.unlocks";
    pub const NESSA_CLOUD_USAGE: &str = "nessaCloud.usage";
    pub const ALL: &[&str] = &[
        NESSA_CLOUD_STATUS,
        NESSA_CLOUD_SIGN_IN,
        NESSA_CLOUD_CANCEL_SIGN_IN,
        NESSA_CLOUD_DISCONNECT,
        NESSA_CLOUD_HOOKS_LIST,
        NESSA_CLOUD_HOOKS_CREATE,
        NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET,
        NESSA_CLOUD_HOOKS_REVOKE,
        NESSA_CLOUD_HOOKS_DEAD_LETTERS,
        NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER,
        DOC_JOIN,
        DOC_KEEP,
        DOC_PERSON_KEY,
        DOC_PART,
        DOC_CHANGE,
        DOC_PRESENCE,
        DOC_DONE,
        DOC_LEAVE,
        PAGE_LIST,
        PAGE_FIND,
        PAGE_READ,
        PAGE_RELEASES,
        PAGE_SAVES,
        PAGE_VISITS,
        PAGE_PUBLISH,
        PAGE_RESTORE,
        PAGE_RESTORE_SAVE,
        PAGE_SET_ACCESS,
        PAGE_REPLACE_LINK,
        PAGE_SET_OPTIONS,
        PAGE_SET_LIVE,
        PAGE_SET_SERVER_UNLOCK,
        PAGE_TAKE_DOWN,
        PAGE_DELETE,
        PAGE_INVITE,
        PAGE_SET_ROLE,
        PAGE_REMOVE_PERSON,
        PAGE_PUBLISH_DRAFT,
        PAGE_CLOSE_DRAFT,
        PAGE_PEOPLE,
        PAGE_COPY,
        PAGE_CHECK_OUT,
        PAGE_STANDING,
        COPIES_STATUS,
        COPIES_SET,
        COPIES_SET_ARTIFACT,
        COPIES_COMPUTERS,
        COPIES_LIST,
        COPIES_FIND,
        COPIES_READ,
        ACCOUNT_KEY_STATUS,
        ACCOUNT_KEY_CREATE,
        ACCOUNT_KEY_REQUEST_APPROVAL,
        ACCOUNT_KEY_CONFIRM_REQUEST,
        ACCOUNT_KEY_CANCEL_REQUEST,
        ACCOUNT_KEY_APPROVALS,
        ACCOUNT_KEY_APPROVE,
        ACCOUNT_KEY_DENY,
        ACCOUNT_KEY_RECOVER,
        ACCOUNT_KEY_DEVICES,
        ACCOUNT_KEY_REMOVE_DEVICE,
        ACCOUNT_KEY_SIGN_OUT_DEVICE,
        ACCOUNT_KEY_REPLACE_CODE,
        ACCOUNT_KEY_ACCEPT_REPLACED,
        ACCOUNT_KEY_SET_SERVER_ACCESS,
        ACCOUNT_KEY_UNLOCKS,
        NESSA_CLOUD_USAGE,
    ];
}
pub struct NessaCloudStatus;
impl Method for NessaCloudStatus {
    const NAME: &'static str = names::NESSA_CLOUD_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = shapes::NessaCloudErrorCode;
}
pub struct NessaCloudSignIn;
impl Method for NessaCloudSignIn {
    const NAME: &'static str = names::NESSA_CLOUD_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = shapes::NessaCloudErrorCode;
}
pub struct NessaCloudCancelSignIn;
impl Method for NessaCloudCancelSignIn {
    const NAME: &'static str = names::NESSA_CLOUD_CANCEL_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = shapes::NessaCloudErrorCode;
}
pub struct NessaCloudDisconnect;
impl Method for NessaCloudDisconnect {
    const NAME: &'static str = names::NESSA_CLOUD_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = shapes::NessaCloudErrorCode;
}
pub struct NessaCloudHooksList;
impl Method for NessaCloudHooksList {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = shapes::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksCreate;
impl Method for NessaCloudHooksCreate {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudHookCreateParams;
    type Answer = shapes::NessaCloudHookCreateResult;
    type Error = shapes::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksSetSigningSecret;
impl Method for NessaCloudHooksSetSigningSecret {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudHookSetSigningSecretParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = shapes::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksRevoke;
impl Method for NessaCloudHooksRevoke {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudHookRevokeParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = shapes::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksDeadLetters;
impl Method for NessaCloudHooksDeadLetters {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_DEAD_LETTERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudDeadLettersResult;
    type Error = shapes::NessaCloudHooksErrorCode;
}
pub struct NessaCloudHooksDismissDeadLetter;
impl Method for NessaCloudHooksDismissDeadLetter {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudDismissDeadLetterParams;
    type Answer = shapes::NessaCloudDeadLettersResult;
    type Error = shapes::NessaCloudHooksErrorCode;
}
pub struct DocJoin;
impl Method for DocJoin {
    const NAME: &'static str = names::DOC_JOIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocJoinParams;
    type Answer = shapes::DocJoinResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocKeep;
impl Method for DocKeep {
    const NAME: &'static str = names::DOC_KEEP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocKeepParams;
    type Answer = shapes::DocKeepResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocPersonKey;
impl Method for DocPersonKey {
    const NAME: &'static str = names::DOC_PERSON_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::DocPersonKeyResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocPart;
impl Method for DocPart {
    const NAME: &'static str = names::DOC_PART;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocPartParams;
    type Answer = shapes::DocPartResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocChange;
impl Method for DocChange {
    const NAME: &'static str = names::DOC_CHANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocChangeParams;
    type Answer = shapes::DocChangeResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocPresence;
impl Method for DocPresence {
    const NAME: &'static str = names::DOC_PRESENCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocPresenceParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocDone;
impl Method for DocDone {
    const NAME: &'static str = names::DOC_DONE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocDoneParams;
    type Answer = shapes::DocDoneResult;
    type Error = shapes::DocErrorCode;
}
pub struct DocLeave;
impl Method for DocLeave {
    const NAME: &'static str = names::DOC_LEAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocLeaveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = shapes::DocErrorCode;
}
pub struct PageList;
impl Method for PageList {
    const NAME: &'static str = names::PAGE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageListParams;
    type Answer = shapes::PageListResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageFind;
impl Method for PageFind {
    const NAME: &'static str = names::PAGE_FIND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageFindParams;
    type Answer = shapes::PageFindResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageRead;
impl Method for PageRead {
    const NAME: &'static str = names::PAGE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageReadParams;
    type Answer = shapes::PageResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageReleases;
impl Method for PageReleases {
    const NAME: &'static str = names::PAGE_RELEASES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageReleasesParams;
    type Answer = shapes::PageReleasesResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageSaves;
impl Method for PageSaves {
    const NAME: &'static str = names::PAGE_SAVES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSavesParams;
    type Answer = shapes::PageSavesResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageVisits;
impl Method for PageVisits {
    const NAME: &'static str = names::PAGE_VISITS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageVisitsParams;
    type Answer = shapes::PageVisitsResult;
    type Error = shapes::PageErrorCode;
}
pub struct PagePublish;
impl Method for PagePublish {
    const NAME: &'static str = names::PAGE_PUBLISH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagePublishParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageRestore;
impl Method for PageRestore {
    const NAME: &'static str = names::PAGE_RESTORE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageRestoreParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageRestoreSave;
impl Method for PageRestoreSave {
    const NAME: &'static str = names::PAGE_RESTORE_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageRestoreSaveParams;
    type Answer = shapes::PageRestoreSaveResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageSetAccess;
impl Method for PageSetAccess {
    const NAME: &'static str = names::PAGE_SET_ACCESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PageSetAccessParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageReplaceLink;
impl Method for PageReplaceLink {
    const NAME: &'static str = names::PAGE_REPLACE_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageReplaceLinkParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageSetOptions;
impl Method for PageSetOptions {
    const NAME: &'static str = names::PAGE_SET_OPTIONS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetOptionsParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageSetLive;
impl Method for PageSetLive {
    const NAME: &'static str = names::PAGE_SET_LIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetLiveParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageSetServerUnlock;
impl Method for PageSetServerUnlock {
    const NAME: &'static str = names::PAGE_SET_SERVER_UNLOCK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetServerUnlockParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageTakeDown;
impl Method for PageTakeDown {
    const NAME: &'static str = names::PAGE_TAKE_DOWN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageTakeDownParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageDelete;
impl Method for PageDelete {
    const NAME: &'static str = names::PAGE_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageDeleteParams;
    type Answer = shapes::PageDeleteResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageInvite;
impl Method for PageInvite {
    const NAME: &'static str = names::PAGE_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageInviteParams;
    type Answer = shapes::PagePersonResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageSetRole;
impl Method for PageSetRole {
    const NAME: &'static str = names::PAGE_SET_ROLE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetRoleParams;
    type Answer = shapes::PagePersonResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageRemovePerson;
impl Method for PageRemovePerson {
    const NAME: &'static str = names::PAGE_REMOVE_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageRemovePersonParams;
    type Answer = shapes::PageRemovePersonResult;
    type Error = shapes::PageErrorCode;
}
pub struct PagePublishDraft;
impl Method for PagePublishDraft {
    const NAME: &'static str = names::PAGE_PUBLISH_DRAFT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagePublishDraftParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageCloseDraft;
impl Method for PageCloseDraft {
    const NAME: &'static str = names::PAGE_CLOSE_DRAFT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageCloseDraftParams;
    type Answer = shapes::PageChangeResult;
    type Error = shapes::PageErrorCode;
}
pub struct PagePeople;
impl Method for PagePeople {
    const NAME: &'static str = names::PAGE_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagePeopleParams;
    type Answer = shapes::PagePeopleResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageCopy;
impl Method for PageCopy {
    const NAME: &'static str = names::PAGE_COPY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PageCopyParams;
    type Answer = shapes::PageArtifactResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageCheckOut;
impl Method for PageCheckOut {
    const NAME: &'static str = names::PAGE_CHECK_OUT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PageCheckOutParams;
    type Answer = shapes::PageArtifactResult;
    type Error = shapes::PageErrorCode;
}
pub struct PageStanding;
impl Method for PageStanding {
    const NAME: &'static str = names::PAGE_STANDING;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("page.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageStandingParams;
    type Answer = shapes::PageStandingResult;
    type Error = shapes::PageErrorCode;
}
pub struct CopiesStatus;
impl Method for CopiesStatus {
    const NAME: &'static str = names::COPIES_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CopiesStatus;
    type Error = shapes::CopiesErrorCode;
}
pub struct CopiesSet;
impl Method for CopiesSet {
    const NAME: &'static str = names::COPIES_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesSetParams;
    type Answer = shapes::CopiesChangeResult;
    type Error = shapes::CopiesErrorCode;
}
pub struct CopiesSetArtifact;
impl Method for CopiesSetArtifact {
    const NAME: &'static str = names::COPIES_SET_ARTIFACT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesSetArtifactParams;
    type Answer = shapes::CopiesChangeResult;
    type Error = shapes::CopiesErrorCode;
}
pub struct CopiesComputers;
impl Method for CopiesComputers {
    const NAME: &'static str = names::COPIES_COMPUTERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesComputersParams;
    type Answer = shapes::CopiesComputersResult;
    type Error = shapes::CopiesErrorCode;
}
pub struct CopiesList;
impl Method for CopiesList {
    const NAME: &'static str = names::COPIES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesListParams;
    type Answer = shapes::CopiesListResult;
    type Error = shapes::CopiesErrorCode;
}
pub struct CopiesFind;
impl Method for CopiesFind {
    const NAME: &'static str = names::COPIES_FIND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesFindParams;
    type Answer = shapes::CopiesFindResult;
    type Error = shapes::CopiesErrorCode;
}
pub struct CopiesRead;
impl Method for CopiesRead {
    const NAME: &'static str = names::COPIES_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesReadParams;
    type Answer = shapes::CopiesReadResult;
    type Error = shapes::CopiesErrorCode;
}
pub struct AccountKeyStatus;
impl Method for AccountKeyStatus {
    const NAME: &'static str = names::ACCOUNT_KEY_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AccountKeyStatus;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyCreate;
impl Method for AccountKeyCreate {
    const NAME: &'static str = names::ACCOUNT_KEY_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyRequestApproval;
impl Method for AccountKeyRequestApproval {
    const NAME: &'static str = names::ACCOUNT_KEY_REQUEST_APPROVAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyConfirmRequest;
impl Method for AccountKeyConfirmRequest {
    const NAME: &'static str = names::ACCOUNT_KEY_CONFIRM_REQUEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyConfirmParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyCancelRequest;
impl Method for AccountKeyCancelRequest {
    const NAME: &'static str = names::ACCOUNT_KEY_CANCEL_REQUEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyApprovals;
impl Method for AccountKeyApprovals {
    const NAME: &'static str = names::ACCOUNT_KEY_APPROVALS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyApprovalsParams;
    type Answer = shapes::AccountKeyApprovalsResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyApprove;
impl Method for AccountKeyApprove {
    const NAME: &'static str = names::ACCOUNT_KEY_APPROVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyApproveParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyDeny;
impl Method for AccountKeyDeny {
    const NAME: &'static str = names::ACCOUNT_KEY_DENY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyDenyParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyRecover;
impl Method for AccountKeyRecover {
    const NAME: &'static str = names::ACCOUNT_KEY_RECOVER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRecoverParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyDevices;
impl Method for AccountKeyDevices {
    const NAME: &'static str = names::ACCOUNT_KEY_DEVICES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyDevicesParams;
    type Answer = shapes::AccountKeyDevicesResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyRemoveDevice;
impl Method for AccountKeyRemoveDevice {
    const NAME: &'static str = names::ACCOUNT_KEY_REMOVE_DEVICE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRemoveDeviceParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeySignOutDevice;
impl Method for AccountKeySignOutDevice {
    const NAME: &'static str = names::ACCOUNT_KEY_SIGN_OUT_DEVICE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeySignOutDeviceParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyReplaceCode;
impl Method for AccountKeyReplaceCode {
    const NAME: &'static str = names::ACCOUNT_KEY_REPLACE_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyReplaceCodeParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyAcceptReplaced;
impl Method for AccountKeyAcceptReplaced {
    const NAME: &'static str = names::ACCOUNT_KEY_ACCEPT_REPLACED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyAcceptReplacedParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeySetServerAccess;
impl Method for AccountKeySetServerAccess {
    const NAME: &'static str = names::ACCOUNT_KEY_SET_SERVER_ACCESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeySetServerAccessParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct AccountKeyUnlocks;
impl Method for AccountKeyUnlocks {
    const NAME: &'static str = names::ACCOUNT_KEY_UNLOCKS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyUnlocksParams;
    type Answer = shapes::AccountKeyUnlocksResult;
    type Error = shapes::AccountKeyErrorCode;
}
pub struct NessaCloudUsage;
impl Method for NessaCloudUsage {
    const NAME: &'static str = names::NESSA_CLOUD_USAGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("credential.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CloudUsage;
    type Error = shapes::CloudUsageErrorCode;
}
