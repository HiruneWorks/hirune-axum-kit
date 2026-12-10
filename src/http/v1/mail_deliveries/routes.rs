use super::{get_mail_delivery::get_mail_delivery, list_mail_deliveries::list_mail_deliveries};
use crate::http::HttpState;
use axum::{Router, routing::get};

pub(in crate::http::v1) fn routes() -> Router<HttpState> {
    Router::new()
        .route("/admin/mail-deliveries", get(list_mail_deliveries))
        .route(
            "/admin/mail-deliveries/{delivery_id}",
            get(get_mail_delivery),
        )
}
