use super::{
    columns::{created_at, uuid_primary_key},
    m20261013_000001_create_accounts::Accounts,
    m20261013_000011_create_jobs::Jobs,
};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum MailDeliveryHistory {
    Table,
    Id,
    JobId,
    AccountId,
    Purpose,
    MaskedRecipient,
    ExpiresAt,
    SmtpAcceptedAt,
    SkippedAt,
    CreatedAt,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use MailDeliveryHistory as History;
        manager
            .create_table(
                Table::create()
                    .table(History::Table)
                    .col(uuid_primary_key(History::Id))
                    .col(
                        ColumnDef::new(History::JobId)
                            .uuid()
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(History::AccountId).uuid().not_null())
                    .col(ColumnDef::new(History::Purpose).string_len(24).not_null())
                    .col(
                        ColumnDef::new(History::MaskedRecipient)
                            .string_len(320)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(History::ExpiresAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(ColumnDef::new(History::SmtpAcceptedAt).timestamp_with_time_zone())
                    .col(ColumnDef::new(History::SkippedAt).timestamp_with_time_zone())
                    .col(created_at(History::CreatedAt))
                    .check(Expr::col(History::Purpose).is_in([
                        "verify_email",
                        "reset_password",
                        "welcome",
                        "password_changed",
                    ]))
                    .foreign_key(
                        ForeignKey::create()
                            .from(History::Table, History::JobId)
                            .to(Jobs::Table, Jobs::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(History::Table, History::AccountId)
                            .to(Accounts::Table, Accounts::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("mail_delivery_history_created")
                    .table(History::Table)
                    .col(History::CreatedAt)
                    .col(History::Id)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("mail_delivery_history_account_created")
                    .table(History::Table)
                    .col(History::AccountId)
                    .col(History::CreatedAt)
                    .col(History::Id)
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(MailDeliveryHistory::Table).to_owned())
            .await
    }
}
