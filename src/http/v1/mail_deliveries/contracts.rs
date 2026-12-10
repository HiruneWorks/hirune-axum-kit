use application::identity::{MailDeliveryPurpose, MailDeliveryStatus, MailDeliverySummary};
use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailDeliveryPurposeOutput {
    VerifyEmail,
    ResetPassword,
    Welcome,
    PasswordChanged,
}

impl From<MailDeliveryPurpose> for MailDeliveryPurposeOutput {
    fn from(purpose: MailDeliveryPurpose) -> Self {
        match purpose {
            MailDeliveryPurpose::VerifyEmail => Self::VerifyEmail,
            MailDeliveryPurpose::ResetPassword => Self::ResetPassword,
            MailDeliveryPurpose::Welcome => Self::Welcome,
            MailDeliveryPurpose::PasswordChanged => Self::PasswordChanged,
        }
    }
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailDeliveryStatusOutput {
    Queued,
    Processing,
    Recovering,
    RetryScheduled,
    SmtpAccepted,
    Failed,
    Skipped,
    OutcomeUnknown,
}

impl From<MailDeliveryStatus> for MailDeliveryStatusOutput {
    fn from(status: MailDeliveryStatus) -> Self {
        match status {
            MailDeliveryStatus::Queued => Self::Queued,
            MailDeliveryStatus::Processing => Self::Processing,
            MailDeliveryStatus::Recovering => Self::Recovering,
            MailDeliveryStatus::RetryScheduled => Self::RetryScheduled,
            MailDeliveryStatus::SmtpAccepted => Self::SmtpAccepted,
            MailDeliveryStatus::Failed => Self::Failed,
            MailDeliveryStatus::Skipped => Self::Skipped,
            MailDeliveryStatus::OutcomeUnknown => Self::OutcomeUnknown,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct MailDeliveryOutput {
    pub id: Uuid,
    pub account_id: Uuid,
    pub purpose: MailDeliveryPurposeOutput,
    pub masked_recipient: String,
    pub status: MailDeliveryStatusOutput,
    pub created_at: DateTime<Utc>,
    /// End of the mail's eligibility window.
    pub expires_at: DateTime<Utc>,
    /// Time the SMTP server accepted the message.
    pub smtp_accepted_at: Option<DateTime<Utc>>,
    pub attempts: i32,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_error_code: Option<String>,
    pub next_retry_at: Option<DateTime<Utc>>,
}

impl From<MailDeliverySummary> for MailDeliveryOutput {
    fn from(delivery: MailDeliverySummary) -> Self {
        Self {
            id: delivery.id,
            account_id: delivery.account_id,
            purpose: delivery.purpose.into(),
            masked_recipient: delivery.masked_recipient,
            status: delivery.status.into(),
            created_at: delivery.created_at,
            expires_at: delivery.expires_at,
            smtp_accepted_at: delivery.smtp_accepted_at,
            attempts: delivery.attempts,
            last_attempt_at: delivery.last_attempt_at,
            last_error_code: delivery.last_error_code,
            next_retry_at: delivery.next_retry_at,
        }
    }
}
