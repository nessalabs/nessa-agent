use crate::hosted::http::{bounded_body, ReqwestHttp};
use crate::nessa_cloud::application::{
    DirectoryAnswer, DirectoryHttp, DirectoryMethod, DirectoryRequest,
};
use crate::nessa_cloud::domain::CloudFailure;
use reqwest::Method;

impl DirectoryHttp for ReqwestHttp {
    fn send(&self, request: &DirectoryRequest) -> Result<DirectoryAnswer, CloudFailure> {
        let method = match request.method {
            DirectoryMethod::Get => Method::GET,
            DirectoryMethod::Put => Method::PUT,
            DirectoryMethod::Delete => Method::DELETE,
        };
        let mut builder = self
            .client()
            .request(method, request.url.clone())
            .header("accept", "application/json");
        for (name, value) in &request.headers {
            builder = builder.header(*name, value);
        }
        let response = builder
            .body(request.body.clone())
            .send()
            .map_err(|_| CloudFailure::Unreachable)?;
        let (status, body) = bounded_body(response).ok_or(CloudFailure::Unreachable)?;
        Ok(DirectoryAnswer { status, body })
    }
}
