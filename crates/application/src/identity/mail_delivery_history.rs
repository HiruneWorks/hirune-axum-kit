use super::{
    AuthenticatedSession, IdentityService, MailDeliveryPurpose,
    repository::mail_delivery_history::{self, DeliveryRow},
    service::principal,
};
use crate::{
    ApplicationError, ApplicationResult,
    authorization::Action,
    pagination::{ChronologicalPageRequest, ChronologicalPosition, Page},
};
use chrono::{DateTime, Utc};
use jobs::JobState;
use sea_orm::{DatabaseTransaction, TransactionTrait};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailDeliveryStatus {
    Queued,
    Processing,
    Recovering,
    RetryScheduled,
    SmtpAccepted,
    Failed,
    Skipped,
    OutcomeUnknown,
}

pub struct MailDeliverySummary {
    pub id: Uuid,
    pub account_id: Uuid,
    pub purpose: MailDeliveryPurpose,
    pub masked_recipient: String,
    pub status: MailDeliveryStatus,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub smtp_accepted_at: Option<DateTime<Utc>>,
    pub attempts: i32,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_error_code: Option<String>,
    pub next_retry_at: Option<DateTime<Utc>>,
}

impl From<DeliveryRow> for MailDeliverySummary {
    fn from(row: DeliveryRow) -> Self {
        let status = if row.smtp_accepted_at.is_some() {
            MailDeliveryStatus::SmtpAccepted
        } else if row.skipped_at.is_some() {
            MailDeliveryStatus::Skipped
        } else {
            match row.job_state {
                JobState::Pending if row.attempts == 0 => MailDeliveryStatus::Queued,
                JobState::Pending => MailDeliveryStatus::RetryScheduled,
                JobState::Running
                    if row.lease_until.is_some_and(|lease| lease > row.observed_at)
                        && row
                            .deadline_at
                            .is_some_and(|deadline| deadline > row.observed_at) =>
                {
                    MailDeliveryStatus::Processing
                }
                JobState::Running => MailDeliveryStatus::Recovering,
                JobState::Failed => MailDeliveryStatus::Failed,
                JobState::Succeeded => MailDeliveryStatus::OutcomeUnknown,
            }
        };
        Self {
            id: row.id,
            account_id: row.account_id,
            purpose: row.purpose,
            masked_recipient: row.masked_recipient,
            status,
            created_at: row.created_at,
            expires_at: row.expires_at,
            smtp_accepted_at: row.smtp_accepted_at,
            attempts: row.attempts,
            last_attempt_at: row.last_attempt_at,
            last_error_code: row.last_error.map(mail_error_code),
            next_retry_at: (status == MailDeliveryStatus::RetryScheduled)
                .then_some(row.available_at),
        }
    }
}

fn mail_error_code(code: String) -> String {
    match code.as_str() {
        "attempts_exhausted"
        | "lease_expired"
        | "execution_timeout"
        | "unknown_job_kind"
        | "invalid_job_payload"
        | "mail_preparation_failed"
        | "smtp_send_failed"
        | "delivery_storage_failed" => code,
        _ => "mail_job_failed".into(),
    }
}

impl IdentityService {
    pub async fn list_mail_deliveries(
        &self,
        actor: &AuthenticatedSession,
        account_id: Option<Uuid>,
        limit: Option<u64>,
        cursor: Option<&str>,
    ) -> ApplicationResult<Page<MailDeliverySummary>> {
        let scope = format!(
            "admin-mail-deliveries:{}:{account_id:?}",
            actor.account_id()
        );
        let page = ChronologicalPageRequest::parse(limit, cursor, &scope)?;
        let transaction = self.database.begin().await?;
        self.require_mail_delivery_administrator(&transaction, actor)
            .await?;
        let rows = mail_delivery_history::list(&transaction, account_id, page).await?;
        transaction.commit().await?;
        Ok(Page::from_chronological_rows(
            rows.into_iter().map(MailDeliverySummary::from).collect(),
            page,
            &scope,
            |delivery| ChronologicalPosition {
                created_at: delivery.created_at,
                id: delivery.id,
            },
        ))
    }

    pub async fn get_mail_delivery(
        &self,
        actor: &AuthenticatedSession,
        delivery_id: Uuid,
    ) -> ApplicationResult<MailDeliverySummary> {
        let transaction = self.database.begin().await?;
        self.require_mail_delivery_administrator(&transaction, actor)
            .await?;
        let row = mail_delivery_history::find(&transaction, delivery_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        transaction.commit().await?;
        Ok(row.into())
    }

    async fn require_mail_delivery_administrator(
        &self,
        transaction: &DatabaseTransaction,
        actor: &AuthenticatedSession,
    ) -> ApplicationResult<()> {
        let account = self
            .lock_authenticated_account(transaction, actor, false)
            .await?;
        self.authorization.require(
            principal(&account),
            Action::ReadMailDeliveryHistory,
            account.id,
            account.id,
            false,
        )
    }
}
