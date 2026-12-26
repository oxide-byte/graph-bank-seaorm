use crate::domain::customer::{CreateCustomer, Customer};
use crate::entity;
use crate::receiver::customer_receiver::{create_customer, get_customer};
use async_graphql::dynamic::Schema as DynamicSchema;
use async_graphql::http::{GraphQLPlaygroundConfig, GraphiQLSource, playground_source};
use async_graphql::{Context, EmptySubscription, Error, ID, Object};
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
    async fn customer(&self, ctx: &Context<'_>, id: ID) -> async_graphql::Result<Option<Customer>> {
        Ok(get_customer(ctx.data::<DatabaseConnection>()?, id).await?)
    }

    #[graphql(entity)]
    async fn find_customer_by_id(
        &self,
        ctx: &Context<'_>,
        id: ID,
    ) -> async_graphql::Result<Customer> {
        get_customer(ctx.data::<DatabaseConnection>()?, id)
            .await?
            .ok_or_else(|| Error::new("Customer not found"))
    }
}

struct Mutation;

#[Object]
impl Mutation {
    async fn create_customer(
        &self,
        ctx: &Context<'_>,
        customer: CreateCustomer,
    ) -> async_graphql::Result<Customer> {
        let CreateCustomer { id, name } = customer;
        Ok(create_customer(ctx.data::<DatabaseConnection>()?, id, name).await?)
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
    use crate::entity::customer;
    use sea_orm::EntityTrait;

    #[tokio::test]
    async fn federation_reads_creates_and_resolves_customer_entities() {
        let test_database = TestDatabase::new().await;
        let db = connect_database(&test_database.url).await.unwrap();
        let schema = federation_schema(db);

        let customer = schema
            .execute(
                "{ _entities(representations: [{ __typename: \"Customer\", id: \"CUSTOMER_1\" }]) { ... on Customer { id name } } }",
            )
            .await;
        assert!(customer.errors.is_empty(), "{:?}", customer.errors);
        assert!(format!("{:?}", customer.data).contains("Customer Name 1 WITH Deposit"));

        let missing = schema
            .execute("{ customer(id: \"MISSING\") { id name } }")
            .await;
        assert!(missing.errors.is_empty(), "{:?}", missing.errors);
        assert!(format!("{:?}", missing.data).contains("Null"));

        let created = schema
            .execute(
                "mutation { createCustomer(customer: { id: \"CUSTOMER_3\", name: \"Created\" }) { id name } }",
            )
            .await;
        assert!(created.errors.is_empty(), "{:?}", created.errors);
        assert!(format!("{:?}", created.data).contains("CUSTOMER_3"));
        drop(schema);
        test_database.cleanup().await;
    }

    #[tokio::test]
    async fn seaography_queries_and_mutations_survive_reconnect() {
        let test_database = TestDatabase::new().await;
        let db = connect_database(&test_database.url).await.unwrap();
        let schema = seaography_schema(db.clone()).unwrap();

        let seeded = schema
            .execute(
                "{ customer(pagination: { page: { limit: 10, page: 0 } }) { nodes { id name } } }",
            )
            .await;
        assert!(seeded.errors.is_empty(), "{:?}", seeded.errors);
        assert!(format!("{:?}", seeded.data).contains("CUSTOMER_1"));

        let created = schema
            .execute(
                "mutation { customerCreateOne(data: { id: \"CUSTOMER_3\", name: \"Seaography created\" }) { id name } }",
            )
            .await;
        assert!(created.errors.is_empty(), "{:?}", created.errors);

        customer::Entity::delete_by_id("CUSTOMER_2")
            .exec(&db)
            .await
            .unwrap();
        drop(schema);
        drop(db);

        let db = connect_database(&test_database.url).await.unwrap();
        let schema = seaography_schema(db.clone()).unwrap();
        let persisted = schema
            .execute(
                "{ customer(pagination: { page: { limit: 10, page: 0 } }) { nodes { id name } } }",
            )
            .await;
        assert!(persisted.errors.is_empty(), "{:?}", persisted.errors);
        let data = format!("{:?}", persisted.data);
        assert!(data.contains("CUSTOMER_3"));
        assert!(!data.contains("CUSTOMER_2"));
        drop(schema);
        test_database.cleanup().await;
    }
}
