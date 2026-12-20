@id("enterprise.manage")
permit (
    principal is NessaEnterprise::Person,
    action in [
        NessaEnterprise::Action::"invite",
        NessaEnterprise::Action::"withdrawInvite",
        NessaEnterprise::Action::"removeOrg",
        NessaEnterprise::Action::"setPolicy",
        NessaEnterprise::Action::"setIdentity",
        NessaEnterprise::Action::"setAdmins",
        NessaEnterprise::Action::"rename",
        NessaEnterprise::Action::"suspend",
        NessaEnterprise::Action::"restore",
        NessaEnterprise::Action::"remove",
        NessaEnterprise::Action::"listPeople",
        NessaEnterprise::Action::"listInvites"
    ],
    resource is NessaEnterprise::Enterprise
)
when {
    resource.admins.contains(principal) &&
    principal.standing == "active"
};

@id("enterprise.recover_admin")
permit (
    principal is NessaEnterprise::Person,
    action == NessaEnterprise::Action::"recoverAdmin",
    resource is NessaEnterprise::Enterprise
)
when {
    resource.admins.contains(principal) &&
    principal.standing == "active"
};

@id("org.own_link")
permit (
    principal is NessaEnterprise::Organization,
    action in [
        NessaEnterprise::Action::"join",
        NessaEnterprise::Action::"leave",
        NessaEnterprise::Action::"offer",
        NessaEnterprise::Action::"withdrawOffer",
        NessaEnterprise::Action::"publish",
        NessaEnterprise::Action::"view"
    ],
    resource is NessaEnterprise::Organization
)
when { principal == resource };

@id("org.bind")
permit (
    principal is NessaEnterprise::Organization,
    action == NessaEnterprise::Action::"bind",
    resource is NessaEnterprise::Enterprise
)
when { principal.state == "joined" || principal.state == "leaving" };

@id("authority.finish_leave")
permit (
    principal is NessaEnterprise::Authority,
    action == NessaEnterprise::Action::"finishLeave",
    resource is NessaEnterprise::Organization
);

@id("authority.invite")
permit (
    principal is NessaEnterprise::Authority,
    action == NessaEnterprise::Action::"invite",
    resource is NessaEnterprise::Enterprise
);

@id("authority.set_own_identity")
permit (
    principal is NessaEnterprise::Authority,
    action == NessaEnterprise::Action::"setOwnIdentity",
    resource is NessaEnterprise::Enterprise
)
when { resource.ofOne };

@id("authority.directory_sync")
permit (
    principal is NessaEnterprise::Authority,
    action in [
        NessaEnterprise::Action::"syncPerson",
        NessaEnterprise::Action::"resync",
        NessaEnterprise::Action::"setDirectoryCaughtUp"
    ],
    resource is NessaEnterprise::Enterprise
);
