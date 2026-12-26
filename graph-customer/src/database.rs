use crate::entity::{customer, seed_state};
#[cfg(test)]
use sea_orm::ConnectionTrait;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ConnectOptions, Database, DatabaseConnection, DbErr,
    EntityTrait, TransactionTrait,
};

pub async fn connect_database(database_url: &str) -> Result<DatabaseConnection, DbErr> {
    let mut options = ConnectOptions::new(database_url.to_owned());
    options.max_connections(1);

    let db = Database::connect(options).await?;
    db.get_schema_builder()
        .register(customer::Entity)
        .register(seed_state::Entity)
        .sync(&db)
        .await?;
    seed_demo_customers(&db).await?;
    Ok(db)
}

async fn seed_demo_customers(db: &DatabaseConnection) -> Result<(), DbErr> {
    if seed_state::Entity::find_by_id("demo_v1")
        .one(db)
        .await?
        .is_some()
    {
        return Ok(());
    }

    let transaction = db.begin().await?;
    for (id, name) in [
        ("CUSTOMER_1", "Customer Name 1 WITH Deposit"),
        ("CUSTOMER_2", "Customer Name 2 NO Deposit"),
    ] {
        customer::ActiveModel {
            id: Set(id.to_owned()),
            name: Set(name.to_owned()),
        }
        .insert(&transaction)
        .await?;
    }
    seed_state::ActiveModel {
        id: Set("demo_v1".to_owned()),
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await
}

#[cfg(test)]
pub(crate) struct TestDatabase {
    pub(crate) url: String,
    base_url: String,
    schema: String,
}

#[cfg(test)]
impl TestDatabase {
    pub(crate) async fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};

        static NEXT_SCHEMA: AtomicU64 = AtomicU64::new(0);

        let base_url = std::env::var("TEST_DATABASE_URL")
            .expect("TEST_DATABASE_URL must be set to run PostgreSQL service tests");
        let schema = format!(
            "customer_test_{}_{}",
            std::process::id(),
            NEXT_SCHEMA.fetch_add(1, Ordering::Relaxed)
        );
        let admin = Database::connect(base_url.clone())
            .await
            .expect("connect to TEST_DATABASE_URL");
        admin
            .execute_unprepared(&format!("CREATE SCHEMA \"{schema}\""))
            .await
            .expect("create isolated PostgreSQL test schema");

        let separator = if base_url.contains('?') { "&" } else { "?" };
        let url = format!("{base_url}{separator}options=-c%20search_path%3D{schema}");
        Self {
            url,
            base_url,
            schema,
        }
    }

    pub(crate) async fn cleanup(self) {
        let admin = Database::connect(self.base_url)
            .await
            .expect("connect to TEST_DATABASE_URL for cleanup");
        admin
            .execute_unprepared(&format!("DROP SCHEMA \"{}\" CASCADE", self.schema))
            .await
            .expect("drop isolated PostgreSQL test schema");
    }
}
