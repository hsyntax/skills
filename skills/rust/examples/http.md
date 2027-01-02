# Serve a lookup through HTTP

Serve `GET /items/{id}` from one shared catalog. Keep `lookup` independent of HTTP. Test the router without opening a port.

```sh
cargo new catalog
cd catalog
cargo add axum@0.8 --no-default-features --features http1,tokio
cargo add tokio@1 --features macros,rt-multi-thread,net
cargo add --dev tower@0.5 --features util
```

Replace `src/main.rs`. A server gets the [multi-thread runtime](../references/defaults.md#runtime-and-threads), so handlers and shared state must be `Send + Sync`. The extractor rejects malformed IDs (400) before the handler runs. An unknown numeric ID returns 404.

```rust
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Router, routing::get};
use std::{collections::HashMap, io, sync::Arc};

type Catalog = HashMap<u64, &'static str>;

fn lookup(items: &Catalog, id: u64) -> Option<&'static str> {
    items.get(&id).copied()
}

async fn item(
    State(items): State<Arc<Catalog>>,
    Path(id): Path<u64>,
) -> Result<&'static str, StatusCode> {
    lookup(&items, id).ok_or(StatusCode::NOT_FOUND)
}

fn app(items: Catalog) -> Router {
    Router::new()
        .route("/items/{id}", get(item))
        .with_state(Arc::new(items))
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app(Catalog::from([(7, "pear")]))).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn routes_valid_missing_and_malformed_ids() {
        let router = app(Catalog::from([(7, "apricot")]));
        for (path, expected) in [
            ("/items/7", StatusCode::OK),
            ("/items/9", StatusCode::NOT_FOUND),
            ("/items/x", StatusCode::BAD_REQUEST),
        ] {
            let req = Request::get(path).body(Body::empty()).unwrap();
            let res = router.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), expected, "{path}");
            if expected == StatusCode::OK {
                let body = to_bytes(res.into_body(), 64).await.unwrap();
                assert_eq!(&body[..], b"apricot");
            }
        }
    }
}
```

Run `cargo test`. For a socket check, start `cargo run` and request `http://127.0.0.1:3000/items/7`. Expect `pear`. The fixture uses static labels. For runtime data, own the values and response. Clone `Bytes` to share an immutable body cheaply.

Router tests cover extraction and response mapping. Before shipping, add the [release profile and allocator](../references/defaults.md). Before deployment, enforce and test [TLS and identity policy](../references/safety.md#tls-and-secrets), request limits, deadlines and shutdown on the real network path.
