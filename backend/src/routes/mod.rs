pub mod admin;
pub mod area_photos;
pub mod auth;
pub mod care;
pub mod community;
pub mod events;
pub mod files;
mod passkey_reset;
pub mod plan;
pub mod plan_visitors;
pub mod rides;
pub mod roles;
pub mod settlements;
pub mod visitors;

use axum::Router;

use crate::state::AppState;

pub fn api() -> Router<AppState> {
    Router::new()
        .merge(auth::router())
        .merge(rides::router())
        .merge(area_photos::router())
        .merge(plan::router())
        .merge(plan_visitors::router())
        .merge(events::router())
        .merge(settlements::router())
        .merge(files::router())
        .merge(community::router())
        .merge(admin::router())
        .merge(roles::router())
        .merge(visitors::router())
        .merge(care::router())
}
