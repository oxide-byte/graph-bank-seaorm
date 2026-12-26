use crate::domain::deposit::Deposit;
use async_graphql::ID;
use sea_orm::{ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter};
use tracing::info;

pub async fn get_deposit(db: &DatabaseConnection, id: ID) -> Result<Option<Deposit>, DbErr> {
    info!("Getting deposit {:?}", id);
    super::super::entity::deposit::Entity::find_by_id(id.to_string())
        .one(db)
        .await
        .map(|deposit| {
            deposit.map(|deposit| Deposit {
                id: ID::from(deposit.id),
                name: deposit.name,
            })
        })
}

pub async fn get_customer_deposit(
    db: &DatabaseConnection,
    customer_id: ID,
) -> Result<Option<Deposit>, DbErr> {
    super::super::entity::deposit::Entity::find()
        .filter(super::super::entity::deposit::Column::CustomerId.eq(customer_id.to_string()))
        .one(db)
        .await
        .map(|deposit| {
            deposit.map(|deposit| Deposit {
                id: ID::from(deposit.id),
                name: deposit.name,
            })
        })
}

pub async fn create_deposit(
    db: &DatabaseConnection,
    id: ID,
    name: String,
    customer_id: Option<ID>,
) -> Result<Deposit, DbErr> {
    use sea_orm::{ActiveModelTrait, ActiveValue::Set};

    let deposit = super::super::entity::deposit::ActiveModel {
        id: Set(id.to_string()),
        name: Set(name),
        customer_id: Set(customer_id.map(|customer_id| customer_id.to_string())),
    }
    .insert(db)
    .await?;

    Ok(Deposit {
        id: ID::from(deposit.id),
        name: deposit.name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn association_is_saved_and_missing_deposits_are_none() {
        let test_database = super::super::super::database::TestDatabase::new().await;
        let db = super::super::super::database::connect_database(&test_database.url)
            .await
            .unwrap();

        let associated = get_customer_deposit(&db, ID::from("CUSTOMER_1"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(associated.id, "DEPOSIT_1");

        let missing = get_deposit(&db, ID::from("MISSING")).await.unwrap();
        assert!(missing.is_none());
        drop(db);
        test_database.cleanup().await;
    }

    #[tokio::test]
    async fn created_deposit_is_queryable_by_customer() {
        let test_database = super::super::super::database::TestDatabase::new().await;
        let db = super::super::super::database::connect_database(&test_database.url)
            .await
            .unwrap();
        create_deposit(
            &db,
            ID::from("DEPOSIT_2"),
            "Savings".to_owned(),
            Some(ID::from("CUSTOMER_2")),
        )
        .await
        .unwrap();

        let associated = get_customer_deposit(&db, ID::from("CUSTOMER_2"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(associated.id, "DEPOSIT_2");
        assert_eq!(associated.name, "Savings");
        drop(db);
        test_database.cleanup().await;
    }
}
