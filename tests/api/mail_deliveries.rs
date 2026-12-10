use super::support;
use anyhow::Context;
use application::{
    database::database_time,
    identity::{
        IdentityService, LoginOutcome, MfaProof,
        entities::{mail_delivery, mail_delivery_history},
    },
};
use axum::http::{StatusCode, header};
use axum_test::TestServer;
use chrono::Duration;
use jobs::{TraceContext, entities::job};
use kit::{bootstrap::bootstrap, http::build_router};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, sea_query::Expr};
use serde_json::Value;
use test_support::{TEST_PASSWORD, TestDatabase};
use uuid::Uuid;

const MAIL_DELIVERIES: &str = "/api/v1/admin/mail-deliveries";

async fn administrator_bearer(
    database: &TestDatabase,
    identity: &IdentityService,
) -> anyhow::Result<(Uuid, String)> {
    let (actor, _) = database.verified_account(identity).await?;
    let email = identity.get_account(&actor).await?.email;
    let enrollment = identity.begin_totp_enrollment(&actor).await?;
    let authenticator = totp_rs::Totp::from_url(&enrollment.authenticator_url)?;
    let recovery_codes = identity
        .confirm_totp_enrollment(
            &actor,
            &enrollment.challenge,
            &authenticator.generate_current().to_string(),
            TraceContext::default(),
        )
        .await?;
    identity
        .set_administrator_by_operator(actor.account_id(), true, TraceContext::default())
        .await?;
    let LoginOutcome::MfaRequired { challenge } = identity
        .login_with_password(&email, TEST_PASSWORD.into(), TraceContext::default())
        .await?
    else {
        anyhow::bail!("administrator sign-in must require MFA");
    };
    let credentials = identity
        .complete_mfa_login(
            &challenge,
            MfaProof::RecoveryCode(recovery_codes[0].clone()),
            TraceContext::default(),
        )
        .await?;
    Ok((actor.account_id(), format!("Bearer {}", credentials.token)))
}

async fn delivery_output(server: &TestServer, authorization: &str, id: Uuid) -> Value {
    let response = server
        .get(&format!("{MAIL_DELIVERIES}/{id}"))
        .add_header(header::AUTHORIZATION, authorization)
        .await;
    response.assert_status_ok();
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    response.json()
}

async fn expire_payload(database: &TestDatabase, delivery_id: Uuid) -> anyhow::Result<()> {
    let now = database_time(&database.connection).await?;
    mail_delivery::Entity::update_many()
        .filter(mail_delivery::Column::Id.eq(delivery_id))
        .col_expr(
            mail_delivery::Column::ExpiresAt,
            Expr::value(now - Duration::minutes(1)),
        )
        .exec(&database.connection)
        .await?;
    Ok(())
}

async fn make_retry_ready(database: &TestDatabase, job_id: Uuid) -> anyhow::Result<()> {
    let now = database_time(&database.connection).await?;
    job::Entity::update_many()
        .filter(job::Column::Id.eq(job_id))
        .col_expr(job::Column::AvailableAt, Expr::value(now))
        .exec(&database.connection)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires PostgreSQL; run just test-api"]
async fn mail_delivery_history_rechecks_admin_and_preserves_queue_results() -> anyhow::Result<()> {
    let database = TestDatabase::create().await?;
    let settings = support::settings(&database)?;
    let app = bootstrap(&settings).await?;
    let (_, ordinary_credentials) = database.verified_account(&app.identity).await?;
    let ordinary = format!("Bearer {}", ordinary_credentials.token);
    let (administrator_id, administrator) = administrator_bearer(&database, &app.identity).await?;
    let server = TestServer::new(build_router(app.clone(), settings.http));
    let recipient = "history-recipient@example.test";
    app.identity
        .register_account(recipient, TEST_PASSWORD.into(), TraceContext::default())
        .await?;
    let delivery = mail_delivery_history::Entity::find()
        .one(&database.connection)
        .await?
        .context("registration delivery must have a history record")?;
    let detail = format!("{MAIL_DELIVERIES}/{}", delivery.id);

    server
        .get(MAIL_DELIVERIES)
        .await
        .assert_status_unauthorized();
    for path in [MAIL_DELIVERIES, detail.as_str()] {
        server
            .get(path)
            .add_header(header::AUTHORIZATION, &ordinary)
            .await
            .assert_status(StatusCode::FORBIDDEN);
    }
    server
        .get(&format!("{MAIL_DELIVERIES}/{}", Uuid::now_v7()))
        .add_header(header::AUTHORIZATION, &administrator)
        .await
        .assert_status(StatusCode::NOT_FOUND);

    let queued = delivery_output(&server, &administrator, delivery.id).await;
    assert_eq!(queued["status"], "queued");
    assert_eq!(queued["purpose"], "verify_email");
    assert_eq!(queued["masked_recipient"], "***@example.test");
    assert_eq!(queued["attempts"], 0);
    assert!(!queued.to_string().contains(recipient));
    assert!(queued.get("ciphertext").is_none());

    let claim = app
        .queue
        .claim(30, 60)
        .await?
        .context("mail job must be ready")?;
    assert_eq!(claim.id, delivery.job_id);
    let processing = delivery_output(&server, &administrator, delivery.id).await;
    assert_eq!(processing["status"], "processing");
    assert!(processing["last_attempt_at"].is_string());
    assert!(processing["next_retry_at"].is_null());

    app.queue
        .finish(&claim, Some(("smtp_send_failed", true)))
        .await?;
    let retry = delivery_output(&server, &administrator, delivery.id).await;
    assert_eq!(retry["status"], "retry_scheduled");
    assert_eq!(retry["attempts"], 1);
    assert_eq!(retry["last_error_code"], "smtp_send_failed");
    assert!(retry["next_retry_at"].is_string());
    assert!(retry["smtp_accepted_at"].is_null());

    make_retry_ready(&database, delivery.job_id).await?;
    let retry_claim = app
        .queue
        .claim(30, 60)
        .await?
        .context("mail retry must be ready")?;
    app.queue
        .finish(
            &retry_claim,
            Some(("private diagnostic@example.test", false)),
        )
        .await?;
    expire_payload(&database, delivery.id).await?;
    app.identity.cleanup_expired_authentication().await?;
    assert!(
        mail_delivery::Entity::find_by_id(delivery.id)
            .one(&database.connection)
            .await?
            .is_none()
    );
    let failed = delivery_output(&server, &administrator, delivery.id).await;
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["attempts"], 2);
    assert_eq!(failed["last_error_code"], "mail_job_failed");
    assert!(failed["next_retry_at"].is_null());

    app.identity
        .register_account(
            "skip@example.test",
            TEST_PASSWORD.into(),
            TraceContext::default(),
        )
        .await?;
    let skipped = mail_delivery_history::Entity::find()
        .filter(mail_delivery_history::Column::Id.ne(delivery.id))
        .one(&database.connection)
        .await?
        .context("second registration must have a history record")?;
    let failed_attempt = app
        .queue
        .claim(30, 60)
        .await?
        .context("second mail job must be ready")?;
    assert_eq!(failed_attempt.id, skipped.job_id);
    app.queue
        .finish(&failed_attempt, Some(("smtp_send_failed", true)))
        .await?;
    make_retry_ready(&database, skipped.job_id).await?;
    expire_payload(&database, skipped.id).await?;
    app.identity.cleanup_expired_authentication().await?;
    let skip_claim = app
        .queue
        .claim(30, 60)
        .await?
        .context("expired mail job must be ready")?;
    assert_eq!(skip_claim.id, skipped.job_id);
    app.identity
        .execute_job(&skip_claim, &app.mailer)
        .await
        .map_err(|failure| anyhow::anyhow!("expired mail handler failed: {}", failure.code))?;
    app.queue.finish(&skip_claim, None).await?;
    let expired = delivery_output(&server, &administrator, skipped.id).await;
    assert_eq!(expired["status"], "skipped");
    assert_eq!(expired["last_error_code"], "smtp_send_failed");
    assert!(expired["next_retry_at"].is_null());
    assert!(expired["smtp_accepted_at"].is_null());

    let first = server
        .get(MAIL_DELIVERIES)
        .add_header(header::AUTHORIZATION, &administrator)
        .add_query_param("limit", 1)
        .await;
    first.assert_status_ok();
    let first: Value = first.json();
    assert_eq!(first["items"][0]["id"], skipped.id.to_string());
    let cursor = first["next_cursor"]
        .as_str()
        .context("history needs a second page")?;
    let second = server
        .get(MAIL_DELIVERIES)
        .add_header(header::AUTHORIZATION, &administrator)
        .add_query_param("cursor", cursor)
        .await;
    second.assert_status_ok();
    assert_eq!(
        second.json::<Value>()["items"][0]["id"],
        delivery.id.to_string()
    );
    let filtered = server
        .get(MAIL_DELIVERIES)
        .add_header(header::AUTHORIZATION, &administrator)
        .add_query_param("account_id", delivery.account_id)
        .await;
    filtered.assert_status_ok();
    assert_eq!(
        filtered.json::<Value>()["items"].as_array().unwrap().len(),
        1
    );
    server
        .get(MAIL_DELIVERIES)
        .add_header(header::AUTHORIZATION, &administrator)
        .add_query_param("account_id", delivery.account_id)
        .add_query_param("cursor", cursor)
        .await
        .assert_status_bad_request();

    job::Entity::delete_by_id(delivery.job_id)
        .exec(&database.connection)
        .await?;
    server
        .get(&detail)
        .add_header(header::AUTHORIZATION, &administrator)
        .await
        .assert_status(StatusCode::NOT_FOUND);

    app.identity
        .set_administrator_by_operator(administrator_id, false, TraceContext::default())
        .await?;
    server
        .get(MAIL_DELIVERIES)
        .add_header(header::AUTHORIZATION, &administrator)
        .await
        .assert_status_unauthorized();
    app.close().await?;
    database.finish().await
}
