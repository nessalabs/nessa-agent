// Who may write, read or use a held app transfer (nessa-gateway installed
// apps, TransferPolicyEvaluator). The facts are the caller and the transfer's
// owner: the principal that began it, or whose answer made it, in its
// organization.

// A transfer is its owner's alone: the same principal, in the same
// organization. Anyone else is refused by default deny and hears that no
// such transfer exists.
@id("apps.transfer.owner")
permit(principal, action == Action::"use", resource)
when {
    context.callerPrincipal == context.ownerPrincipal &&
    context.callerOrganization == context.ownerOrganization
};
