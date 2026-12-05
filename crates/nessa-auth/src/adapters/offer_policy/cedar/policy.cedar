@id("offer.from_own_registration")
permit(principal, action == Action::"offer", resource)
when { context.registration_owner == context.person };
@id("withdraw.own_offer")
permit(principal, action == Action::"withdraw", resource)
when { context.offer_from == context.person };
@id("reach.person")
permit(principal, action == Action::"reach", resource)
when { context.subject_kind == "person" && context.subject_id == context.person };
@id("reach.team")
permit(principal, action == Action::"reach", resource)
when { context.subject_kind == "group" && context.groups.contains(context.subject_id) };
