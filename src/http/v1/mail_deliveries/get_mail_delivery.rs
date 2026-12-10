use super::contracts::MailDeliveryOutput;
use crate::http::{
    HttpState,
    error::ApiError,
    extract::{ApiPath, Session},
};
use axum::{Json, extract::State};
use uuid::Uuid;

/// Get a delivery and its current queue status. Requires a global administrator session.
#[utoipa::path(get, path="/api/v1/admin/mail-deliveries/{delivery_id}", tag="Mail Deliveries", security(("cookieAuth"=[]),("bearerAuth"=[])), params(("delivery_id"=Uuid,Path)), responses((status=200,body=MailDeliveryOutput)))]
pub async fn get_mail_delivery(
    State(state): State<HttpState>,
    Session(actor): Session,
    ApiPath(delivery_id): ApiPath<Uuid>,
) -> Result<Json<MailDeliveryOutput>, ApiError> {
    Ok(Json(
        state
            .app
            .identity
            .get_mail_delivery(&actor, delivery_id)
            .await?
            .into(),
    ))
}
