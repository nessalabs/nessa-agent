mod account;
mod account_key;
mod asked;
mod copies;
mod docs;
mod its_person;
mod pages;
mod refusal;
mod webhooks;

pub use account::{AccountArea, ConnectedCloud};
#[cfg(test)]
pub(crate) use account_key::the_page_after;
pub use account_key::{AccountKeyArea, AccountKeyParts};
pub use copies::{CopiesArea, NoCopies};
pub use docs::{DocsArea, LibraryDoor};
pub use its_person::ItsPerson;
pub use pages::{
    PageBuilderRoutes, PageBuilding, PageViews, PagesArea, PublishedViews, SignedInBuilding,
};
pub use webhooks::{ChatClosed, HookChats, WebhooksArea};

macro_rules! answers {
    ($area:ident { $($method:ident => $answer:path,)+ }) => {
        impl $area {
            pub fn routes(self: &std::sync::Arc<Self>) -> nessa_gateway_frame::Routes {
                nessa_gateway_frame::Routes::new()
                    $(.on::<nessa_contract_cloud::methods::$method, _>(self))+
            }
        }

        $(
            #[async_trait::async_trait]
            impl nessa_gateway_frame::Handle<nessa_contract_cloud::methods::$method> for $area {
                async fn handle(
                    &self,
                    caller: &nessa_gateway_frame::Caller,
                    params: <nessa_contract_cloud::methods::$method
                        as nessa_product_values::Method>::Params,
                ) -> Result<
                    <nessa_contract_cloud::methods::$method as nessa_product_values::Method>::Answer,
                    nessa_gateway_frame::Refused<
                        <nessa_contract_cloud::methods::$method as nessa_product_values::Method>::Error,
                    >,
                > {
                    Ok($answer(self, caller, params).await?)
                }
            }
        )+
    };
}

use answers;
