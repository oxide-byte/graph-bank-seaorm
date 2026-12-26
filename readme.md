# GRAPH-BANK

## Introduction

This Project is a simplified Demo for Federated GraphQL in use of Apollo RoverCLI.

Origin: https://github.com/oxide-byte/graph-bank transformed to SeaORM + Seaography.

Both subgraphs use SeaORM with separate PostgreSQL databases for persistence. Seaography exposes generated query, filter, pagination, and CRUD APIs alongside the existing federation schemas.

It considers two subgraphs:

* Customer
* Deposit

linked as a Supergraph based on the relation: a Customer owns a Deposit.

I reused my project: https://github.com/oxide-byte/rust-observability to add some Observability on the different modules.

A sample for Backend CRUD (Query + Mutation + Subscription) and frontend implementation in Leptos can be found at: https://github.com/oxide-byte/rust-berlin-leptos (it uses a Juniper/Axum backend). After this experience, I prefer the async-graphql framework.

## Diagram
```mermaid
flowchart LR
    Client[User / Client] -->|GraphQL queries| Router[Supergraph Router<br/>rover dev<br/>http://127.0.0.1:4000]

    subgraph Subgraphs
        Customer[graph-customer<br/>http://127.0.0.1:8080<br/>/graphiql, /playground]:::svc
        Deposit[graph-deposit<br/>http://127.0.0.1:8081<br/>/graphiql, /playground]:::svc
    end

    Router -->|federated queries| Customer
    Router -->|federated queries| Deposit

    classDef svc fill:#e3f2fd,stroke:#1e88e5,color:#0d47a1;
    classDef router fill:#fff3e0,stroke:#fb8c00,color:#e65100;
    class Router router;
```

## Apollo RoverCLI

The implementation of the Super-Graph is based on Apollo RoverCLI. When you like to use it follow the installation guide:

https://www.apollographql.com/docs/rover/getting-started

and an account: 

https://studio.apollographql.com

I follow currently only the Free Developer subscription but consider the pricing policy on your date, as it could change:

https://www.apollographql.com/pricing

## Dockerized

The project includes a docker-compose.yml that builds the Rust modules and runs the following components:

* graph-customer
* graph-deposit
* postgres-customer
* postgres-deposit
* loki
* promtail
* prometheus
* grafana

The RoverCLI managed router is not included in docker-compose because it requires credentials from your Apollo account.

Building the service binaries locally requires Rust 1.95 or newer; the Docker builder images use Rust 1.95 to support the current `sysinfo` dependency.

The subgraphs use separate PostgreSQL 17 databases. Docker Compose stores them in the persistent `customer_postgres_data` and `deposit_postgres_data` volumes and waits for each database health check before starting its subgraph. The local defaults expect PostgreSQL at `localhost:5432`; Compose uses the `postgres-customer` and `postgres-deposit` service names and publishes the databases on loopback ports `15432` and `15433` for local tools/tests. Both environments can be overridden with `DATABASE_URL`.

The Compose credentials (`graph_customer` and `graph_deposit`, each used as the development password) are for local development only; provide secret credentials and a managed PostgreSQL deployment outside development. Existing SQLite database files are not converted automatically—migrate their data to PostgreSQL before switching the service URL if you need to preserve it.

Service tests use `TEST_DATABASE_URL` to connect to a PostgreSQL test database. The test user must be allowed to create schemas; each test creates an isolated schema and drops it when complete. For example, with the Compose customer database running, set it to `postgres://graph_customer:graph_customer@localhost:15432/graph_customer`.

## RoverCLI

Starting SuperGraph with RoverCLI:

```shell
rover dev --supergraph-config supergraph.yaml --router-config router-config-dev.yaml
```

Note: rover dev is intended for local development only and is not production-ready. A production deployment strategy should be evaluated case by case.

## Application Links

When docker-compose and the RoverCLI are running, your environment exposes the following ports:

* http://127.0.0.1:8080/           : graph-customer service
* http://127.0.0.1:8080/graphiql   : graph-customer GraphiQL Interface
* http://127.0.0.1:8080/playground : graph-customer Playground Interface
* http://127.0.0.1:8080/seaography : graph-customer generated GraphQL API
* http://127.0.0.1:8080/seaography/playground : graph-customer generated API playground
* http://127.0.0.1:8081/           : graph-deposit service
* http://127.0.0.1:8081/graphiql   : graph-deposit GraphiQL Interface
* http://127.0.0.1:8081/playground : graph-deposit Playground Interface
* http://127.0.0.1:8081/seaography : graph-deposit generated GraphQL API
* http://127.0.0.1:8081/seaography/playground : graph-deposit generated API playground
* http://127.0.0.1:4000/           : RoverCLI SuperGraph service
* http://127.0.0.1:3000/           : Grafana Dashboard (admin/admin)
* http://127.0.0.1:9090/           : Prometheus

## Quickstart

1. Start the subgraphs and observability stack:
   
   docker compose up --build

2. Start the supergraph router (in a separate terminal):
   
   rover dev --supergraph-config supergraph.yaml --router-config router-config-dev.yaml

3. Run sample queries:
   
   - See http/customer-query.http
   - See http/deposit-query.http
   - See http/super-graph-query.http

## Introspect Graphs

We can introspect the Graphs by different ways.

With RoverCLI:

Customer:

```shell
rover subgraph introspect http://localhost:8080
```

Deposit:

```shell
rover subgraph introspect http://localhost:8081
```

With a HTTP Request:

```
curl -X POST --location "http://127.0.0.1:8080" \
    -H "Content-Type: application/json" \
    -d '{"query":"{ _service { sdl } }"}'
```

With http://127.0.0.1:4000/ on Schema Diff:

![alt text](doc/images/schema-diff.png "schema-diff")

## Querying

The subgraphs can be queried individually. If you use a JetBrains tool, you can use the sample requests under the /http folder.

Here some transformed curl samples:

For Customer:
```
curl -X POST --location "http://127.0.0.1:8080" \
    -H "Content-Type: application/json" \
    -d '{"query":"{ customer(id: \"CUSTOMER_1\") {id name }} "}'
```
For Deposit:
```
curl -X POST --location "http://127.0.0.1:8081" \
    -H "Content-Type: application/json" \
    -d '{"query":"{ deposit(id: \"DEPOSIT_1\") { id name }}"}'
```

The request for the SuperGraph, linking the data together:
```
curl -X POST --location "http://127.0.0.1:4000" \
    -H "Content-Type: application/json" \
    -d '{"query":"{ customer(id: \"CUSTOMER_1\") {id name deposit { id name }}}"}'
```

## SeaORM and Seaography

The original federated API remains at `/` for the Apollo supergraph. Seaography is exposed separately so generated CRUD operations do not change the federation schema contract:

* Customer: `http://127.0.0.1:8080/seaography`
* Deposit: `http://127.0.0.1:8081/seaography`
* Interactive playgrounds are available at `/seaography/playground` on each service.

The default local database URLs connect to `graph_customer` and `graph_deposit` on PostgreSQL at `localhost:5432`. Compose stores the service databases in separate persistent PostgreSQL volumes. Set `DATABASE_URL` to override a service's PostgreSQL connection. The demo records are seeded once per database; deleting one does not cause it to be re-created on restart.

Example Seaography queries and create mutations are in `http/seaography-crud.http`. Use new IDs when repeating the create examples because IDs are unique.

or you could use http://127.0.0.1:4000/ Explorer:

![alt text](doc/images/query_sample.png "query sample")

In Grafana, we could see in a simplified table the different requests entering: http://127.0.0.1:3000/

![alt text](doc/images/grafana.png "Grafana")

## Some Parts Highlighted

The creation of the Supergraph is configured in supergraph.yaml. The customer and deposit subgraphs are discovered via the URLs defined in the configuration:

```yaml
federation_version: 2
subgraphs:

  customer:
    routing_url: http://127.0.0.1:8080
    schema:
      subgraph_url: http://127.0.0.1:8080

  deposit:
    routing_url: http://127.0.0.1:8081
    schema:
      subgraph_url: http://127.0.0.1:8081
```

The customer is the common component in the SuperGraph. It is declared in graph-customer:

```rust
#[derive(SimpleObject)]
pub struct Customer {
    pub id: ID,
    pub name: String,
}
```

without notification of a deposit. 

The deposit has also a Customer configuration:

```rust
pub struct Customer {
    pub id: ID,
}

#[Object(extends)]
impl Customer {
    #[graphql(external)]
    async fn id(&self) -> &ID {
        &self.id
    }

    async fn deposit(&self) -> Option<Deposit> {
        ...
    }
}
```

In the deposit subgraph, the customer type contains only the customer id and is defined as Object(extends). The self.id provides the customer ID and is used to look up a related deposit. The #[graphql(external)] marks the id as coming from the base Customer defined in the other subgraph, enabling federation to link them.

## External Links

* https://async-graphql.github.io/async-graphql/en/index.html
* https://www.apollographql.com/docs/rover
* https://www.apollographql.com/docs/graphos/schema-design
* https://specs.apollo.dev/

## Open Points

* Correlation/Tracing IDs across the supergraph and subgraphs to follow a request end-to-end and analyze its impact.
* Production readiness: rover dev is for development only; a production router/deployment approach needs to be defined (e.g., Apollo Router) and documented. Consider cloud targets like AWS AppSync where applicable.
* Error handling: add patterns for surfacing and aggregating errors across subgraphs.

GraphQL are nice to see, but not to take light footed. The impact on problems like N+1, deepness, and incorrect usage of the API in overfetching could have a major business impact on your IT infrastructure.  

## Alternative

An alternative to https://www.apollographql.com/ can be found under:
https://the-guild.dev/ but not explored currently.