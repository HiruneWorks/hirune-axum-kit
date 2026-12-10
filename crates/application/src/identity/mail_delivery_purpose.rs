use mail::MailPurpose;
use sea_orm::entity::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::N(24))")]
pub enum MailDeliveryPurpose {
    #[sea_orm(string_value = "verify_email")]
    VerifyEmail,
    #[sea_orm(string_value = "reset_password")]
    ResetPassword,
    #[sea_orm(string_value = "welcome")]
    Welcome,
    #[sea_orm(string_value = "password_changed")]
    PasswordChanged,
}

impl From<MailPurpose> for MailDeliveryPurpose {
    fn from(purpose: MailPurpose) -> Self {
        match purpose {
            MailPurpose::VerifyEmail => Self::VerifyEmail,
            MailPurpose::ResetPassword => Self::ResetPassword,
            MailPurpose::Welcome => Self::Welcome,
            MailPurpose::PasswordChanged => Self::PasswordChanged,
        }
    }
}
