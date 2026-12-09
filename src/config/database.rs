use laravel::config::database::Database;
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    // The default ("postgres") connection comes entirely from the environment
    // (DATABASE_URL, DB_CONNECTION, ...). There is deliberately no hardcoded
    // fallback here: a deployment without DATABASE_URL must fail loudly
    // instead of silently connecting password-less to a local database. The
    // old hardcoded `postgres://postgres@127.0.0.1/laravel` fallback is what
    // broke every session-backed route (e.g. GET /admin/ 500'd) on any host
    // without trust auth, because the database session driver reads and
    // writes through this default connection.
    Database::from_env(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel::config::Env;
    use laravel::config::database::Source;

    #[test]
    fn no_database_url_means_no_connection() {
        let env = Env::from_iter([("DB_CONNECTION", "postgres")]);
        let database = database(&env);
        assert!(
            database.connections.is_empty(),
            "without DATABASE_URL there must be no password-less fallback connection, found: {:?}",
            database.connections.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn database_url_defines_the_default_connection() {
        let url = "postgres://app:secret@db.internal:5432/app";
        let env = Env::from_iter([("DB_CONNECTION", "postgres"), ("DATABASE_URL", url)]);
        let database = database(&env);
        let connection = database
            .connections
            .get("postgres")
            .expect("DATABASE_URL must define the postgres connection");
        assert!(
            matches!(&connection.source, Source::Url(found) if found == url),
            "the postgres connection must come from DATABASE_URL, not a hardcoded URL"
        );
    }
}
