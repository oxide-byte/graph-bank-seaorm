use async_graphql::{Context, ID, InputObject, Object, SimpleObject};
use sea_orm::DatabaseConnection;
use tracing::info;

pub struct Customer {
    pub id: ID,
}

#[Object(extends)]
impl Customer {
    #[graphql(external)]
    async fn id(&self) -> &ID {
        &self.id
    }

    async fn deposit(&self, ctx: &Context<'_>) -> async_graphql::Result<Option<Deposit>> {
        info!("Getting deposit for customer: {:?}", self.id);
        Ok(crate::receiver::deposit_receiver::get_customer_deposit(
            ctx.data::<DatabaseConnection>()?,
            self.id.clone(),
        )
            .await?)
    }
}


#[derive(SimpleObject)]
pub struct Deposit {
    pub id: ID,
    pub name: String,
}

#[derive(InputObject)]
pub struct CreateDeposit {
    pub id: ID,
    pub name: String,
    pub customer_id: Option<ID>,
}