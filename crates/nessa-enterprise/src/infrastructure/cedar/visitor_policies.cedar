@id("visitor.vouch.allow")
permit (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
);

@id("visitor.vouch.not_person_session")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when { !context.isPersonSession };

@id("visitor.vouch.grant_missing")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when { context.isPersonSession && !context.hasGrant };

@id("visitor.vouch.view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when { context.isPersonSession && context.hasGrant && !context.viewFresh };

@id("visitor.vouch.target_not_joined")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh && !context.targetJoined
};

@id("visitor.vouch.not_active_member")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh &&
    context.targetJoined && !context.activeMemberHere
};

@id("visitor.vouch.sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"vouch",
    resource is NessaEnterprise::Resource
)
when {
    context.isPersonSession && context.hasGrant && context.viewFresh &&
    context.targetJoined && context.activeMemberHere && !context.sharingInOn
};

@id("visitor.vouch.target_has_no_origin")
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

@id("visitor.admit.other_enterprise")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when { !context.sameEnterprise };

@id("visitor.admit.not_sibling")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && !context.signerJoined };

@id("visitor.admit.not_member_of_signer")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && context.signerJoined && !context.activeMemberOfSigner };

@id("visitor.admit.not_toward_here")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    !context.towardHere
};

@id("visitor.admit.expired")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && !context.current
};

@id("visitor.admit.view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && !context.viewFresh
};

@id("visitor.admit.signer_sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action in [NessaEnterprise::Action::"admit", NessaEnterprise::Action::"refresh"],
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.towardHere && context.current && context.viewFresh && !context.signerSharingIn
};

@id("visitor.admit.sharing_out_off")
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

@id("visitor.admit.no_offer")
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

@id("visitor.admit.withdrawn_since_dial")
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

@id("visitor.admit.dial_ahead")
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

@id("visitor.admit.subject_not_reaching")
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

@id("visitor.admit.older_statement")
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

@id("visitor.admit.roster_warming")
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

@id("visitor.admit.other_key")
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

@id("visitor.admit.other_person")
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

@id("visitor.admit.not_newer_in_window")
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

@id("visitor.call.other_enterprise")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when { !context.sameEnterprise };

@id("visitor.call.not_sibling")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && !context.signerJoined };

@id("visitor.call.not_member_of_signer")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when { context.sameEnterprise && context.signerJoined && !context.activeMemberOfSigner };

@id("visitor.call.expired")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    !context.current
};

@id("visitor.call.view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && !context.viewFresh
};

@id("visitor.call.signer_sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && !context.signerSharingIn
};

@id("visitor.call.sharing_out_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"call",
    resource is NessaEnterprise::Resource
)
when {
    context.sameEnterprise && context.signerJoined && context.activeMemberOfSigner &&
    context.current && context.viewFresh && context.signerSharingIn && !context.sharingOut
};

@id("visitor.call.no_offer")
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

@id("visitor.call.withdrawn_since_dial")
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

@id("visitor.call.subject_not_reaching")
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

@id("visitor.share_grant.view_too_old")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when { !context.viewFresh };

@id("visitor.share_grant.sharing_out_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when { context.viewFresh && !context.sharingOut };

@id("visitor.share_grant.sibling_not_joined")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when { context.viewFresh && context.sharingOut && !context.siblingJoined };

@id("visitor.share_grant.sibling_sharing_in_off")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when {
    context.viewFresh && context.sharingOut && context.siblingJoined &&
    !context.siblingSharingIn
};

@id("visitor.share_grant.subject_not_present")
forbid (
    principal is NessaEnterprise::Visitor,
    action == NessaEnterprise::Action::"share_grant",
    resource is NessaEnterprise::Resource
)
when {
    context.viewFresh && context.sharingOut && context.siblingJoined &&
    context.siblingSharingIn && !context.subjectPresent
};
