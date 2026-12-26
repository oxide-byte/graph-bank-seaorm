use crate::domain::customer::Customer;
use async_graphql::ID;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, DatabaseConnection, DbErr, EntityTrait};
use tracing::info;

pub async fn get_customer(db: &DatabaseConnection, id: ID) -> Result<Option<Customer>, DbErr> {
    info!("Getting customer {:?}", id);
    super::super::entity::customer::Entity::find_by_id(id.to_string())
        .one(db)
        .await
        .map(|customer| {
            customer.map(|customer| Customer {
                id: ID::from(customer.id),
                name: customer.name,
            })
        })
}

pub async fn create_customer(
    db: &DatabaseConnection,
    id: ID,
    name: String,
) -> Result<Customer, DbErr> {
    let customer = super::super::entity::customer::ActiveModel {
        id: Set(id.to_string()),
        name: Set(name),
    }
        .insert(db)
        .await?;

    Ok(Customer {
        id: ID::from(customer.id),
        name: customer.name,
    })
}