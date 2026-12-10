use super::super::{MailDeliveryPurpose, entities::mail_delivery_history as history};
use crate::pagination::ChronologicalPageRequest;
use chrono::{DateTime, Utc};
use jobs::{
    JobState,
    entities::{job, job_attempt},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseTransaction, DbErr, EntityTrait,
    ExprTrait, FromQueryResult, JoinType, QueryFilter, QueryOrder, QuerySelect, Select, Set,
    sea_query::{Condition, Expr, Func, Order, Query},
};
use uuid::Uuid;

pub(in crate::identity) async fn insert(
    transaction: &DatabaseTransaction,
    id: Uuid,
    job_id: Uuid,
    account_id: Uuid,
    purpose: MailDeliveryPurpose,
    masked_recipient: String,
    expires_at: DateTime<Utc>,
) -> Result<(), DbErr> {
    history::ActiveModel {
        id: Set(id),
        job_id: Set(job_id),
        account_id: Set(account_id),
        purpose: Set(purpose),
        masked_recipient: Set(masked_recipient),
        expires_at: Set(expires_at),
        ..Default::default()
    }
    .insert(transaction)
    .await?;
    Ok(())
}

pub(in crate::identity) async fn record_acceptance(
    transaction: &DatabaseTransaction,
    id: Uuid,
    accepted_at: DateTime<Utc>,
) -> Result<(), DbErr> {
    history::Entity::update_many()
        .col_expr(history::Column::SmtpAcceptedAt, Expr::value(accepted_at))
        .filter(history::Column::Id.eq(id))
        .filter(history::Column::SmtpAcceptedAt.is_null())
        .exec(transaction)
        .await?;
    Ok(())
}

pub(in crate::identity) async fn record_skip(
    transaction: &DatabaseTransaction,
    id: Uuid,
    skipped_at: DateTime<Utc>,
) -> Result<(), DbErr> {
    history::Entity::update_many()
        .col_expr(history::Column::SkippedAt, Expr::value(skipped_at))
        .filter(history::Column::Id.eq(id))
        .filter(history::Column::SkippedAt.is_null())
        .filter(history::Column::SmtpAcceptedAt.is_null())
        .exec(transaction)
        .await?;
    Ok(())
}

#[derive(FromQueryResult)]
pub(in crate::identity) struct DeliveryRow {
    pub id: Uuid,
    pub account_id: Uuid,
    pub purpose: MailDeliveryPurpose,
    pub masked_recipient: String,
    pub expires_at: DateTime<Utc>,
    pub smtp_accepted_at: Option<DateTime<Utc>>,
    pub skipped_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub job_state: JobState,
    pub attempts: i32,
    pub available_at: DateTime<Utc>,
    pub lease_until: Option<DateTime<Utc>>,
    pub deadline_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub observed_at: DateTime<Utc>,
}

fn delivery_rows() -> Select<history::Entity> {
    let last_attempt_error = Query::select()
        .column(job_attempt::Column::ErrorCode)
        .from(job_attempt::Entity)
        .and_where(
            Expr::col((job_attempt::Entity, job_attempt::Column::JobId))
                .equals((job::Entity, job::Column::Id)),
        )
        .and_where(job_attempt::Column::ErrorCode.is_not_null())
        .order_by(job_attempt::Column::Attempt, Order::Desc)
        .limit(1)
        .to_owned();
    history::Entity::find()
        .join(
            JoinType::InnerJoin,
            history::Entity::belongs_to(job::Entity)
                .from(history::Column::JobId)
                .to(job::Column::Id)
                .into(),
        )
        .join(
            JoinType::LeftJoin,
            job::Entity::belongs_to(job_attempt::Entity)
                .from(job::Column::Id)
                .to(job_attempt::Column::JobId)
                .on_condition(|jobs, attempts| {
                    Condition::all().add(
                        Expr::col((jobs, job::Column::Attempts))
                            .equals((attempts, job_attempt::Column::Attempt)),
                    )
                })
                .into(),
        )
        .column_as(job::Column::State, "job_state")
        .column(job::Column::Attempts)
        .column(job::Column::AvailableAt)
        .column(job::Column::LeaseUntil)
        .column(job::Column::DeadlineAt)
        .expr_as(
            Func::coalesce([
                Expr::col((job::Entity, job::Column::LastError)),
                last_attempt_error.into(),
            ]),
            "last_error",
        )
        .column_as(job_attempt::Column::StartedAt, "last_attempt_at")
        .expr_as(Func::cust("statement_timestamp"), "observed_at")
}

pub(in crate::identity) async fn list(
    connection: &impl ConnectionTrait,
    account_id: Option<Uuid>,
    page: ChronologicalPageRequest,
) -> Result<Vec<DeliveryRow>, DbErr> {
    let mut query = delivery_rows();
    if let Some(account_id) = account_id {
        query = query.filter(history::Column::AccountId.eq(account_id));
    }
    query
        .filter(page.condition(
            (history::Entity, history::Column::CreatedAt),
            (history::Entity, history::Column::Id),
        ))
        .order_by_desc(history::Column::CreatedAt)
        .order_by_desc(history::Column::Id)
        .limit(page.limit + 1)
        .into_model::<DeliveryRow>()
        .all(connection)
        .await
}

pub(in crate::identity) async fn find(
    connection: &impl ConnectionTrait,
    delivery_id: Uuid,
) -> Result<Option<DeliveryRow>, DbErr> {
    delivery_rows()
        .filter(history::Column::Id.eq(delivery_id))
        .into_model::<DeliveryRow>()
        .one(connection)
        .await
}
