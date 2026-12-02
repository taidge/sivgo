//! HTTP request handlers for the Sivgo web API.

pub mod agent;
pub mod assets;
pub mod auth;
pub mod documents;
pub mod export;
pub mod health;
pub mod oauth;
pub mod openapi;
pub mod plugins;
pub mod preferences;
pub mod shares;

use crate::{errors::ApiError, store::Store};
use salvo::prelude::*;
use uuid::Uuid;

fn store(depot: &Depot) -> Result<&Store, ApiError> {
    depot
        .obtain::<Store>()
        .map_err(|_| ApiError::internal("Store unavailable"))
}

fn account(depot: &Depot) -> Result<(&Store, Uuid), ApiError> {
    Ok((
        store(depot)?,
        crate::auth::get_user_id(depot)
            .ok_or_else(|| ApiError::unauthorized("Not authenticated"))?,
    ))
}

fn identifier(req: &Request, name: &str) -> Result<Uuid, ApiError> {
    req.param(name)
        .ok_or_else(|| ApiError::bad_request(format!("Invalid {name}")))
}

async fn body<T: serde::de::DeserializeOwned>(req: &mut Request) -> Result<T, ApiError> {
    req.parse_json()
        .await
        .map_err(|e| ApiError::bad_request(format!("Invalid request body: {e}")))
}
