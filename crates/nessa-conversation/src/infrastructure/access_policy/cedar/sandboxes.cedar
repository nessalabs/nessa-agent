@id("sandbox.egress")
permit (principal is NessaConversation::Conversation, action == NessaConversation::Action::"sandbox.egress", resource is NessaConversation::EgressHost)
when { principal.organization == resource.organization && (resource.origin == "default" || resource.origin == "connector") };
