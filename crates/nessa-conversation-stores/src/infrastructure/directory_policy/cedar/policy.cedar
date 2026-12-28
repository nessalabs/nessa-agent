@id("directory.read")
permit(principal, action, resource)
when {
    context.within && context.read && context.operation == "read"
};
@id("directory.write")
permit(principal, action, resource)
when {
    context.within && context.write && context.operation == "write" &&
    context.approval == "allowed" && context.approver == "owner"
};
@id("directory.write.linked")
permit(principal, action, resource)
when {
    context.subject == "project" &&
    context.within && context.write && context.operation == "write"
};
@id("directory.ask")
permit(principal, action, resource)
when {
    context.subject == "project" && context.manage == "ask"
};
@id("directory.exec.requires_boundary")
forbid(principal, action, resource)
when { context.operation == "exec" }
unless { context.enforced_exec_boundary };
@id("directory.manage")
permit(principal, action, resource)
when {
    !context.paired &&
    (context.manage == "list" ||
     (context.owns_target && (context.manage == "revoke" || context.target_active)))
};
