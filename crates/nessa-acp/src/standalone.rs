//! What a program needs to know of an agent that it runs by itself, without a
//! gateway that has a catalog and a keychain.
#![deny(missing_docs)]

use crate::binding::{AcpBinding, VendorWire};
use nessa_agent_domain::common::value_objects::{TokenLimits, Url};
use nessa_agent_domain::model_metadata::{
    entities::ModelMetadata,
    value_objects::{Modalities, ModelDescription, ModelFeatures, ModelKey, ModelProvider},
    MetadataError,
};
use nessa_types::agents::Credential;

const DOCUMENTATION: &str = "https://agentclientprotocol.com/";

#[allow(private_bounds)]
impl<V: VendorWire> AcpBinding<V>
where
    V::Facts: Default,
{
    /// The model that Nessa runs this agent with when nobody chose one.
    pub fn default_model() -> Option<&'static str> {
        let bundled = V::descriptor(&V::Facts::default()).launch.bundled.as_ref();
        bundled.map(|adapter| adapter.default_model)
    }

    /// The model the agent calls `id`, of which nothing else is known: it takes
    /// text, uses tools and is held to `limits`. The agent says when it starts
    /// whether it has such a model.
    ///
    /// # Errors
    /// `id` is empty or has a space or a control character in it.
    pub fn model_named(
        id: impl Into<String>,
        limits: TokenLimits,
    ) -> Result<ModelMetadata, MetadataError> {
        let id = id.into();
        let provider = ModelProvider::of(V::descriptor(&V::Facts::default()));
        let key = ModelKey::new(provider, id.clone())?;
        let page = Url::new(DOCUMENTATION).expect("a constant address");
        let description = ModelDescription::new(id, None, page)?;
        let text = Modalities::new(true, false, false)?;
        let features = ModelFeatures::new(text, text, true, false, false);
        Ok(ModelMetadata::new(key, description, features, limits))
    }

    /// The variables that say where the agent keeps its own settings and sign-in.
    pub fn settings_variables() -> &'static [&'static str] {
        V::descriptor(&V::Facts::default())
            .launch
            .inherited_environment
    }

    /// The variables that can hold a credential for the agent, in the order
    /// they are read.
    pub fn credential_variables() -> impl Iterator<Item = &'static str> {
        let held = match V::descriptor(&V::Facts::default()).credential {
            Credential::Native => &[][..],
            Credential::Kept { environment } => environment,
        };
        held.iter().map(|(name, _)| *name)
    }
}
