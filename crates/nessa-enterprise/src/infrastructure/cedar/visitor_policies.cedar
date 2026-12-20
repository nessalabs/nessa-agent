@id("visitor.vouch.allow")
permit (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
);

@id("not_person_session")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when { !context.isPersonSession };

@id("grant_missing")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when { context.isPersonSession && !context.hasGrant };

@id("view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when { context.isPersonSession && context.hasGrant && !context.viewFresh };

@id("target_not_joined")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh && !context.targetJoined
};

@id("not_active_member")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh &&
    context.targetJoined && !context.activeMemberHere
};

@id("sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh &&
    context.targetJoined && context.activeMemberHere && !context.sharingInOn
};

@id("target_has_no_origin")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh &&
    context.targetJoined && context.activeMemberHere && context.sharingInOn &&
    !context.targetHasOrigin
};

@id("visitor.admit.allow")
permit (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
);

@id("other_enterprise")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when { !context.sameEnterprise };

@id("not_sibling")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && !context.signerJoined };

@id("not_member_of_signer")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && context.signerJoined && !context.activeMemberOfSigner };

@id("not_toward_here")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    !context.towardHere
};

@id("expired")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && !context.current
};

@id("view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && !context.viewFresh
};

@id("signer_sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && !context.signerSharingIn
};

@id("sharing_out_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    !context.sharingOut
};

@id("no_offer")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && !context.offerLive
};

@id("withdrawn_since_dial")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && !context.notWithdrawnSinceDial
};

@id("dial_ahead")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    !context.notDialAhead
};

@id("subject_not_reaching")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    context.notDialAhead && !context.subjectReaches
};

@id("older_statement")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    context.notDialAhead && context.subjectReaches && !context.notOlderStatement
};

@id("roster_warming")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    context.notDialAhead && context.subjectReaches && context.notOlderStatement &&
    !context.rosterReady
};

@id("other_key")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"refresh",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    context.notDialAhead && context.subjectReaches && context.notOlderStatement &&
    context.rosterReady && !context.sameKey
};

@id("other_person")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"refresh",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    context.notDialAhead && context.subjectReaches && context.notOlderStatement &&
    context.rosterReady && context.sameKey && !context.samePerson
};

@id("not_newer_in_window")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"refresh",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && context.signerSharingIn &&
    context.sharingOut && context.offerLive && context.notWithdrawnSinceDial &&
    context.notDialAhead && context.subjectReaches && context.notOlderStatement &&
    context.rosterReady && context.sameKey && context.samePerson && !context.newerInWindow
};

@id("visitor.call.allow")
permit (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
);

@id("other_enterprise")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when { !context.sameEnterprise };

@id("not_sibling")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && !context.signerJoined };

@id("not_member_of_signer")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && context.signerJoined && !context.activeMemberOfSigner };

@id("expired")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    !context.current
};

@id("view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && !context.viewFresh
};

@id("signer_sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && !context.signerSharingIn
};

@id("sharing_out_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && context.signerSharingIn && !context.sharingOut
};

@id("no_offer")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && context.signerSharingIn && context.sharingOut &&
    !context.offerLive
};

@id("withdrawn_since_dial")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && context.signerSharingIn && context.sharingOut &&
    context.offerLive && !context.notWithdrawnSinceDial
};

@id("subject_not_reaching")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && context.signerSharingIn && context.sharingOut &&
    context.offerLive && context.notWithdrawnSinceDial && !context.subjectReaches
};

@id("visitor.share_grant.allow")
permit (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
);

@id("view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when { !context.viewFresh };

@id("sharing_out_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when { context.viewFresh && !context.sharingOut };

@id("sibling_not_joined")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when { context.viewFresh && context.sharingOut && !context.siblingJoined };

@id("sibling_sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when {
    context.viewFresh && context.sharingOut && context.siblingJoined &&
    !context.siblingSharingIn
};

@id("subject_not_present")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when {
    context.viewFresh && context.sharingOut && context.siblingJoined &&
    context.siblingSharingIn && !context.subjectPresent
};
