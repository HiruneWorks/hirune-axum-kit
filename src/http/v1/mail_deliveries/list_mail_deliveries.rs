use super::contracts::MailDeliveryOutput;
use crate::http::{
    HttpState,
    error::ApiError,
    extract::{ApiQuery, Session},
};
use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Deserialize, IntoParams, Validate)]
#[serde(deny_unknown_fields)]
pub struct MailDeliveryQuery {
    pub account_id: Option<Uuid>,
    #[validate(range(min = 1, max = 100))]
    #[param(minimum = 1, maximum = 100)]
    pub limit: Option<u64>,
    #[validate(length(max = 512))]
    #[param(max_length = 512)]
    pub cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct MailDeliveryPageOutput {
    pub items: Vec<MailDeliveryOutput>,
    pub next_cursor: Option<String>,
}

/// List email delivery history. Requires a global administrator session.
#[utoipa::path(get, path="/api/v1/admin/mail-deliveries", tag="Mail Deliveries", security(("cookieAuth"=[]),("bearerAuth"=[])), params(MailDeliveryQuery), responses((status=200,body=MailDeliveryPageOutput)))]
pub async fn list_mail_deliveries(
    State(state): State<HttpState>,
    Session(actor): Session,
    ApiQuery(query): ApiQuery<MailDeliveryQuery>,
) -> Result<Json<MailDeliveryPageOutput>, ApiError> {
    let page = state
        .app
        .identity
        .list_mail_deliveries(
            &actor,
            query.account_id,
            query.limit,
            query.cursor.as_deref(),
        )
        .await?;
    Ok(Json(MailDeliveryPageOutput {
        items: page.items.into_iter().map(Into::into).collect(),
        next_cursor: page.next_cursor,
    }))
}
