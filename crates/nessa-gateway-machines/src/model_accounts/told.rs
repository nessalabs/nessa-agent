use nessa_agent_launch::spec::EgressProvider;
use nessa_auth_ports::domain::GroupId;
use nessa_contract_machines::shapes::{ModelAccountView, ModelProviderName};
use nessa_conversation::application::model_accounts::ModelAccounts;

pub(super) fn provider_of(name: ModelProviderName) -> EgressProvider {
    match name {
        ModelProviderName::Anthropic => EgressProvider::Anthropic,
        ModelProviderName::Openai => EgressProvider::Openai,
    }
}

fn provider_name(provider: EgressProvider) -> ModelProviderName {
    match provider {
        EgressProvider::Anthropic => ModelProviderName::Anthropic,
        EgressProvider::Openai => ModelProviderName::Openai,
    }
}

pub(super) fn view(accounts: &ModelAccounts, group: &GroupId, root: &GroupId) -> ModelAccountView {
    let keys = accounts.keys(group);
    ModelAccountView {
        group_id: group.as_str().to_owned(),
        revision: accounts.revision.get(),
        items: keys.into_iter().map(provider_name).collect(),
        falls_back_to_organization: accounts.falls_back(group, root),
    }
}
