use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct GlobalPaymentMethod {
    pub id: i64,
    pub name: String,
    #[default]
    pub description: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct UserPaymentMethod {
    pub id: i64,
    pub user_id: i64,
    pub global_method_id: i64,
    pub account_number: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
