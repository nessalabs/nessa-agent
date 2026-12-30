@id("enterprise.local_admin_list_invites")
permit (
    principal is NessaEnterpriseLocal::Person,
    action == NessaEnterpriseLocal::Action::"listInvites",
    resource is NessaEnterpriseLocal::Enterprise
)
when {
    resource.ofOne &&
    principal.role == "admin"
};
