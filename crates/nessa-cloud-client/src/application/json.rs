use serde::Serialize;

use crate::domain::{CloudRequest, DeviceToken, Method, RequestProblem, Target, TokenProblem};

impl CloudRequest {
    pub fn json<Body: Serialize + ?Sized>(
        method: Method,
        target: Target,
        body: &Body,
    ) -> Result<Self, RequestProblem> {
        let bytes = serde_json::to_vec(body).map_err(|_| RequestProblem::NotJson)?;
        Ok(Self::json_bytes(method, target, bytes))
    }

    pub fn post<Body: Serialize + ?Sized>(
        target: Target,
        body: &Body,
    ) -> Result<Self, RequestProblem> {
        Self::json(Method::Post, target, body)
    }

    pub fn put<Body: Serialize + ?Sized>(
        target: Target,
        body: &Body,
    ) -> Result<Self, RequestProblem> {
        Self::json(Method::Put, target, body)
    }
}

impl DeviceToken {
    pub fn read(text: impl Into<String>) -> Result<Self, TokenProblem> {
        Self::read_with(text.into(), |claims| serde_json::from_slice(claims).ok())
    }
}
