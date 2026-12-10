use crate::identity::MailDeliveryPurpose;
use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "mail_delivery_history")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub job_id: Uuid,
    pub account_id: Uuid,
    pub purpose: MailDeliveryPurpose,
    #[sea_orm(column_type = "String(StringLen::N(320))")]
    pub masked_recipient: String,
    pub expires_at: DateTimeUtc,
    pub smtp_accepted_at: Option<DateTimeUtc>,
    pub skipped_at: Option<DateTimeUtc>,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
