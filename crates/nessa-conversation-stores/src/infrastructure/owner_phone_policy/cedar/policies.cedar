@id("owner-phone.invalid-linkage")
forbid (principal is NessaPhone::Phone, action, resource is NessaPhone::Scope)
when {
    principal.owner != principal.purposeOwner ||
    principal.organization != principal.purposeOrganization ||
    principal.membership != principal.purposeMembership ||
    principal.audience != principal.purposeAudience ||
    principal.credential != principal.purposeCredential ||
    principal.purposeAudience != resource.gatewayId ||
    principal.receiverId != principal.purposeReceiver ||
    principal.receiverOwner != principal.purposeOwner ||
    principal.receiverOrganization != principal.purposeOrganization ||
    principal.receiverCredential != principal.purposeCredential ||
    !principal.receiverActive
};

@id("owner-phone.foreign-organization")
forbid (principal is NessaPhone::Phone, action, resource is NessaPhone::Scope)
when { principal.purposeOrganization != resource.organization };

@id("owner-phone.is-its-owner")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"phone.act", resource is NessaPhone::Scope);
