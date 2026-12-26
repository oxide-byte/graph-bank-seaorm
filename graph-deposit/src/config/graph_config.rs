use crate::domain::deposit::{CreateDeposit, Customer, Deposit};
use crate::entity;
use crate::receiver::deposit_receiver::{create_deposit, get_deposit};
use async_graphql::dynamic::Schema as DynamicSchema;
use async_graphql::http::{GraphQLPlaygroundConfig, GraphiQLSource, playground_source};
use async_graphql::{Context, EmptySubscription, ID, Object};
use async_graphql_axum::GraphQL;
use axum::response::IntoResponse;
use axum::routing::{get, post_service};
use axum::{Router, response};
use sea_orm::DatabaseConnection;
use seaography::{Builder, BuilderContext};
use std::sync::LazyLock;

type Schema = async_graphql::Schema<Query, Mutation, EmptySubscription>;

struct Query;

#[Object]
impl Query {
    async fn deposit(&self, ctx: &Context<'_>, id: ID) -> async_graphql::Result<Option<Deposit>> {
        Ok(get_deposit(ctx.data::<DatabaseConnection>()?, id).await?)
    }

    #[graphql(entity)]
    async fn find_customer_by_id(&self, _ctx: &Context<'_>, id: ID) -> Customer {
        Customer { id }
    }
}

struct Mutation;

#[Object]
impl Mutation {
    async fn create_deposit(
        &self,
        ctx: &Context<'_>,
        deposit: CreateDeposit,
    ) -> async_graphql::Result<Deposit> {
        let CreateDeposit {
            id,
            name,
            customer_id,
        } = deposit;
        Ok(create_deposit(ctx.data::<DatabaseConnection>()?, id, name, customer_id).await?)
    }
}

async fn graphiql() -> impl IntoResponse {
    response::Html(GraphiQLSource::build().endpoint("/").finish())
}

async fn playground() -> impl IntoResponse {
    response::Html(playground_source(GraphQLPlaygroundConfig::new("/")))
}

async fn seaography_playground() -> impl IntoResponse {
    response::Html(playground_source(GraphQLPlaygroundConfig::new(
        "/seaography",
    )))
}

static SEAOGRAPHY_CONTEXT: LazyLock<BuilderContext> = LazyLock::new(BuilderContext::default);

fn seaography_schema(
    db: DatabaseConnection,
) -> Result<DynamicSchema, async_graphql::dynamic::SchemaError> {
    entity::register_entity_modules(Builder::new(&SEAOGRAPHY_CONTEXT, db.clone()))
        .schema_builder()
        .data(db)
        .finish()
}

pub fn graph_routes(db: DatabaseConnection) -> Result<Router, async_graphql::dynamic::SchemaError> {
    let schema = federation_schema(db.clone());
    let seaography_schema = seaography_schema(db)?;

    Ok(Router::new()
        .route("/", post_service(GraphQL::new(schema)))
        .route("/graphiql", get(graphiql))
        .route("/playground", get(playground))
        .route("/seaography", post_service(GraphQL::new(seaography_schema)))
        .route("/seaography/playground", get(seaography_playground)))
}

fn federation_schema(db: DatabaseConnection) -> Schema {
    Schema::build(Query, Mutation, EmptySubscription)
        .data(db)
        .enable_federation()
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{TestDatabase, connect_database};

    #[tokio::test]
    async fn federation_resolves_association_and_missing_deposits() {
        let test_database = TestDatabase::new().await;
        let db = connect_database(&test_database.url).await.unwrap();
        let schema = federation_schema(db);

        let associated = schema
            .execute(
                "{ _entities(representations: [{ __typename: \"Customer\", id: \"CUSTOMER_1\" }]) { ... on Customer { id deposit { id name } } } }",
            )
            .await;
        assert!(associated.errors.is_empty(), "{:?}", associated.errors);
        let data = format!("{:?}", associated.data);
        assert!(data.contains("DEPOSIT_1"));
        assert!(data.contains("Deposit for Customer 1"));

        let missing = schema
            .execute("{ deposit(id: \"MISSING\") { id name } }")
            .await;
        assert!(missing.errors.is_empty(), "{:?}", missing.errors);
        assert!(format!("{:?}", missing.data).contains("Null"));
        drop(schema);
        test_database.cleanup().await;
    }

    #[tokio::test]
    async fn seaography_queries_and_associated_mutations_survive_reconnect() {
        let test_database = TestDatabase::new().await;
        let db = connect_database(&test_database.url).await.unwrap();
        let schema = seaography_schema(db.clone()).unwrap();

        let created = schema
            .execute(
                "mutation { depositCreateOne(data: { id: \"DEPOSIT_2\", name: \"Savings\", customerId: \"CUSTOMER_2\" }) { id name customerId } }",
            )
            .await;
        assert!(created.errors.is_empty(), "{:?}", created.errors);
        drop(schema);
        drop(db);

        let db = connect_database(&test_database.url).await.unwrap();
        let schema = seaography_schema(db.clone()).unwrap();
        let persisted = schema
            .execute(
                "{ deposit(filters: { id: { eq: \"DEPOSIT_2\" } }, pagination: { page: { limit: 10, page: 0 } }) { nodes { id name customerId } } }",
            )
            .await;
        assert!(persisted.errors.is_empty(), "{:?}", persisted.errors);
        let data = format!("{:?}", persisted.data);
        assert!(data.contains("DEPOSIT_2"));
        assert!(data.contains("CUSTOMER_2"));

        let federation = federation_schema(db);
        let associated = federation
            .execute(
                "{ _entities(representations: [{ __typename: \"Customer\", id: \"CUSTOMER_2\" }]) { ... on Customer { deposit { id name } } } }",
            )
            .await;
        assert!(associated.errors.is_empty(), "{:?}", associated.errors);
        assert!(format!("{:?}", associated.data).contains("DEPOSIT_2"));
        drop(associated);
        drop(federation);
        test_database.cleanup().await;
    }
}
