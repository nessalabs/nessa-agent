use nessa_auth::domain::Grant;
use nessa_product_values::shapes::{ProductGrant, ProductResource};

pub(super) fn product_grant(grant: &Grant) -> ProductGrant {
    ProductGrant {
        action: grant.action().as_str().to_owned(),
        resource: ProductResource {
            organization_id: grant.resource().organization_id().as_str().to_owned(),
            id: grant.resource().id().as_str().to_owned(),
        },
    }
}

#[cfg(test)]
#[path = "../../tests/product/credential_shapes.rs"]
mod tests;
