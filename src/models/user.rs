use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    /// Gates the custom admin panel and the bot `/admin` login.
    #[default]
    pub is_admin: bool,
    /// Telegram chat ID the admin saved for password recovery
    /// (user design 2026-12-09): the /admin/forgottenpassword flow
    /// sends its one-time reset code here. Saved ahead of time from
    /// the Dashboard Security card; null = no recovery target.
    pub recovery_telegram_id: Option<i64>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A Telegram-delivered admin password reset code (user order
/// 2026-12-09). Only the SHA-256 hash of the 6-digit code is stored;
/// codes expire after 10 minutes, allow at most 5 verification
/// attempts, and are single-use.
#[model]
pub struct AdminPasswordReset {
    pub id: i64,
    pub user_id: i64,
    pub code_hash: String,
    pub expires_at: Timestamp,
    #[default]
    pub attempts: i64,
    pub used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
