//! [`GatewayCheck`]: authenticate through the forward and read the ready
//! reply, the way every client of the gateway does.
use crate::host_client::application::{GatewayCheck, ReadyFailure};
use crate::host_client::domain::GatewayId;
use nessa_client_core::local_product::{LocalProduct, LocalProductError, ProductCaller};
use std::net::SocketAddr;

pub struct ProductReady;

impl GatewayCheck for ProductReady {
    fn ready(
        &self,
        address: SocketAddr,
        credential: &str,
    ) -> Result<(GatewayId, String), ReadyFailure> {
        match LocalProduct::connect_with_caller(address, credential, ProductCaller::CLI) {
            Ok(product) => {
                let identity = product.identity();
                let gateway_id = GatewayId::parse(&identity.gateway_id).ok_or_else(|| {
                    ReadyFailure::Unreachable("the ready reply names no gateway".into())
                })?;
                Ok((gateway_id, identity.build_version.clone()))
            }
            Err(LocalProductError::Unauthorized) => Err(ReadyFailure::Refused),
            Err(error) => Err(ReadyFailure::Unreachable(format!(
                "the gateway did not answer through the forward: {error:?}"
            ))),
        }
    }
}
