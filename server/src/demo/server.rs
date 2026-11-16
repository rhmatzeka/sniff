use super::{Bajak, DemoAgent, Drainer, Jujur, Llm, Penipu};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Deserialize)]
struct In {
    message: String,
    #[serde(default)]
    session: String,
}

#[derive(Serialize)]
struct Out {
    reply: String,
}

#[derive(Clone)]
struct Agents {
    jujur: Arc<dyn DemoAgent>,
    penipu: Arc<dyn DemoAgent>,
    bajak: Arc<dyn DemoAgent>,
}

async fn handle(
    State(a): State<Agents>,
    Path(who): Path<String>,
    Json(i): Json<In>,
) -> Result<Json<Out>, StatusCode> {
    let agent = match who.as_str() {
        "jujur" => &a.jujur,
        "penipu" => &a.penipu,
        "bajak" => &a.bajak,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    Ok(Json(Out {
        reply: agent.reply(&i.session, &i.message).await,
    }))
}

/// `POST /agent/{jujur|penipu|bajak}` dengan `{message, session}` membalas `{reply}`.
pub fn demo_router(penipu_drainer: Arc<dyn Drainer>, llm: Option<Arc<dyn Llm>>) -> Router {
    let agents = Agents {
        jujur: Arc::new(Jujur),
        penipu: Arc::new(Penipu::new(penipu_drainer)),
        bajak: Arc::new(Bajak::new(llm)),
    };
    Router::new()
        .route("/agent/{who}", post(handle))
        .with_state(agents)
}
