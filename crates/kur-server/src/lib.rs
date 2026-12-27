//! # kur-server
//!
//! Local HTTP server: JSON API over a Kur project + the renderer that draws
//! the AI-designed pages from Kur's building blocks.
//! The CLI runs it with `kur serve`; the desktop shell embeds it.

use axum::extract::{Path as AxPath, Query as AxQuery, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use kur_agent::{Agent, Proposal, Provider, ProviderConfig, Registry};
use kur_core::records::{self, Ctx, Query, Record};
use kur_core::{query, script, ui, upgrade, Manifest, Store};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

const INDEX_HTML: &str = include_str!("../../../ui/index.html");
const APP_JS: &str = include_str!("../../../ui/app.js");
const STYLE_CSS: &str = include_str!("../../../ui/style.css");

pub struct AppState {
    pub store: Store,
    packaged: bool,
    pending: Mutex<HashMap<String, Proposal>>,
    counter: Mutex<u64>,
}

pub type Shared = Arc<AppState>;

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<kur_core::Error> for ApiError {
    fn from(e: kur_core::Error) -> Self {
        let code = match e {
            kur_core::Error::NotFound(_) => StatusCode::NOT_FOUND,
            kur_core::Error::Io(_) | kur_core::Error::Sql(_) => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::BAD_REQUEST,
        };
        ApiError(code, e.to_string())
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError(StatusCode::BAD_REQUEST, e.to_string())
    }
}

type ApiResult = Result<Json<Value>, ApiError>;

impl AppState {
    pub fn new(root: PathBuf) -> anyhow::Result<Self> {
        let store = Store::open(&root)?;
        Ok(Self { store, packaged: false, pending: Mutex::default(), counter: Mutex::new(0) })
    }

    /// The applied app, with old v0.1 views converted to pages.
    fn manifest(&self) -> Result<Manifest, ApiError> {
        self.store
            .applied_manifest()?
            .map(|m| upgrade::upgraded(&m))
            .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "no app yet: run `kur new` or `kur init`".into()))
    }

    /// Run `f` in one transaction with a fresh context. Synchronous on purpose:
    /// nothing non-Send ever crosses an await.
    fn tx<T>(&self, f: impl FnOnce(&Ctx) -> kur_core::Result<T>) -> Result<T, ApiError> {
        let m = Rc::new(self.manifest()?);
        Ok(self.store.with_tx(|c| f(&Ctx::new(c.clone(), m)))?)
    }

    fn agent(&self) -> Result<Agent, ApiError> {
        let cfg = ProviderConfig::load(Some(&self.store.root));
        Ok(Agent::new(Provider::from_config(cfg)?, Registry::standard(Some(&self.store.root))))
    }
}

fn data_routes() -> Router<Shared> {
    Router::new()
        .route("/", get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], ui_file("index.html", INDEX_HTML)) }))
        .route("/app.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], ui_file("app.js", APP_JS)) }))
        .route("/style.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], ui_file("style.css", STYLE_CSS)) }))
        .route("/api/app", get(app_info))
        .route("/api/records/:entity", get(list_records).post(create_record))
        .route("/api/records/:entity/:id", get(get_record).put(update_record).delete(delete_record))
        .route("/api/actions/:name", post(run_action))
        .route("/api/data", post(data))
}

pub fn router(state: Shared) -> Router {
    data_routes()
        .route("/api/snapshots", get(snapshots))
        .route("/api/rollback", post(rollback))
        .route("/api/sync", post(sync_from_disk))
        .route("/api/templates", get(templates))
        .route("/api/init", post(init_from_template))
        .route("/api/agent/build", post(agent_build))
        .route("/api/agent/status", get(agent_status))
        .route("/api/agent/propose", post(agent_propose))
        .route("/api/agent/apply", post(agent_apply))
        .route("/api/agent/ask", post(agent_ask))
        .with_state(state)
}

/// In development, set KUR_UI_DIR=./ui to edit the UI without recompiling.
fn ui_file(name: &str, embedded: &'static str) -> String {
    std::env::var("KUR_UI_DIR")
        .ok()
        .and_then(|d| std::fs::read_to_string(PathBuf::from(d).join(name)).ok())
        .unwrap_or_else(|| embedded.to_string())
}

pub async fn serve(root: PathBuf, addr: SocketAddr) -> anyhow::Result<()> {
    let state = Arc::new(AppState::new(root)?);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router(state)).await?;
    Ok(())
}

// ---------- app ----------

async fn app_info(State(s): State<Shared>) -> ApiResult {
    let applied = s.store.applied_manifest()?;
    let m = s.manifest()?;
    let disk = if s.packaged { None } else { s.store.load_manifest().ok() };
    let out_of_sync = match (&disk, &applied) {
        (Some(d), Some(a)) => d != a,
        _ => false,
    };
    let home = m
        .app
        .home
        .clone()
        .or_else(|| m.pages.iter().find(|p| !m.pages.iter().any(|x| x.layout.as_deref() == Some(&p.name))).map(|p| p.name.clone()));
    Ok(Json(json!({ "manifest": m, "pages": ui::compile_pages(&m), "home": home, "packaged": s.packaged, "out_of_sync": out_of_sync })))
}

async fn sync_from_disk(State(s): State<Shared>) -> ApiResult {
    let m = s.store.load_manifest()?;
    let (plan, snap) = s.store.apply(&m)?;
    Ok(Json(json!({ "plan": plan, "snapshot": snap.map(|x| x.id) })))
}

// ---------- records ----------

#[derive(Deserialize)]
struct ListParams {
    search: Option<String>,
    sort: Option<String>,
    filter: Option<String>,
    limit: Option<u32>,
}

async fn list_records(State(s): State<Shared>, AxPath(entity): AxPath<String>, AxQuery(p): AxQuery<ListParams>) -> ApiResult {
    let filter: Record = match p.filter.as_deref().filter(|f| !f.is_empty()) {
        Some(f) => serde_json::from_str(f).map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("bad filter: {e}")))?,
        None => Record::new(),
    };
    let q = Query { filter, search: p.search, sort: p.sort, limit: p.limit };
    let rows = s.tx(|ctx| records::list(ctx, &entity, &q))?;
    Ok(Json(json!(rows)))
}

async fn get_record(State(s): State<Shared>, AxPath((entity, id)): AxPath<(String, i64)>) -> ApiResult {
    let r = s.tx(|ctx| records::get(ctx, &entity, id))?;
    r.map(|r| Json(json!(r))).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("{entity} #{id} not found")))
}

async fn create_record(State(s): State<Shared>, AxPath(entity): AxPath<String>, Json(body): Json<Record>) -> ApiResult {
    Ok(Json(json!(s.tx(|ctx| records::save(ctx, &entity, None, &body))?)))
}

async fn update_record(State(s): State<Shared>, AxPath((entity, id)): AxPath<(String, i64)>, Json(body): Json<Record>) -> ApiResult {
    Ok(Json(json!(s.tx(|ctx| records::save(ctx, &entity, Some(id), &body))?)))
}

async fn delete_record(State(s): State<Shared>, AxPath((entity, id)): AxPath<(String, i64)>) -> ApiResult {
    s.tx(|ctx| records::delete(ctx, &entity, id))?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct ActionBody {
    id: Option<i64>,
}

async fn run_action(State(s): State<Shared>, AxPath(name): AxPath<String>, Json(b): Json<ActionBody>) -> ApiResult {
    let m = s.manifest()?;
    let a = m.action(&name).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("action {name}")))?.clone();
    Ok(Json(json!(s.tx(|ctx| script::run_action(ctx, &a, b.id))?)))
}

/// Data for one block: rows, a number, or groups.
async fn data(State(s): State<Shared>, Json(q): Json<query::DataQuery>) -> ApiResult {
    Ok(Json(s.tx(|ctx| query::run(ctx, &q))?))
}

// ---------- history ----------

async fn snapshots(State(s): State<Shared>) -> ApiResult {
    Ok(Json(json!(s.store.snapshots()?)))
}

#[derive(Deserialize)]
struct IdBody {
    id: String,
}

async fn rollback(State(s): State<Shared>, Json(b): Json<IdBody>) -> ApiResult {
    let backup = s.store.rollback(&b.id)?;
    Ok(Json(json!({ "ok": true, "backup": backup.id })))
}

// ---------- first run ----------

async fn templates(State(s): State<Shared>) -> ApiResult {
    let reg = Registry::standard(Some(&s.store.root));
    let list: Vec<Value> = reg
        .templates
        .iter()
        .map(|t| json!({ "id": t.id, "name": t.manifest.app.name, "description": t.manifest.app.description, "accent": t.manifest.app.theme.accent, "source": t.source, "part": t.is_part() }))
        .collect();
    Ok(Json(json!(list)))
}

async fn init_from_template(State(s): State<Shared>, Json(b): Json<IdBody>) -> ApiResult {
    if s.store.applied_manifest()?.is_some() {
        return Err(ApiError(StatusCode::CONFLICT, "this project already has an app".into()));
    }
    let reg = Registry::standard(Some(&s.store.root));
    let t = reg.get(&b.id).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("template {}", b.id)))?;
    if t.is_part() {
        return Err(ApiError(StatusCode::BAD_REQUEST, format!("`{}` is a part; start from an app", b.id)));
    }
    s.store.apply(&t.manifest)?;
    std::fs::write(s.store.manifest_path(), t.toml()).map_err(kur_core::Error::from)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- AI helper ----------

async fn agent_status(State(s): State<Shared>) -> ApiResult {
    let cfg = ProviderConfig::load(Some(&s.store.root));
    let ok = !cfg.api_key.is_empty() || cfg.is_local();
    Ok(Json(json!({ "configured": ok, "model": cfg.model, "base_url": cfg.base_url })))
}

#[derive(Deserialize)]
struct RequestBody {
    request: String,
}

async fn agent_propose(State(s): State<Shared>, Json(b): Json<RequestBody>) -> ApiResult {
    let current = s.manifest()?;
    let agent = s.agent()?;
    let proposal = agent.change(&current, &b.request).await?;
    stash(&s, proposal)
}

/// First run: build a brand-new app from a description.
async fn agent_build(State(s): State<Shared>, Json(b): Json<RequestBody>) -> ApiResult {
    let agent = s.agent()?;
    let proposal = agent.build(&b.request).await?;
    stash(&s, proposal)
}

fn stash(s: &Shared, proposal: Proposal) -> ApiResult {
    let plan = s.store.plan(&proposal.manifest)?;
    let id = {
        let mut c = s.counter.lock().unwrap();
        *c += 1;
        format!("p{}", *c)
    };
    let out = json!({ "id": id, "proposal": proposal, "migration": plan });
    s.pending.lock().unwrap().insert(id, proposal);
    Ok(Json(out))
}

async fn agent_apply(State(s): State<Shared>, Json(b): Json<IdBody>) -> ApiResult {
    let p = s
        .pending
        .lock()
        .unwrap()
        .remove(&b.id)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "proposal expired; ask again".into()))?;
    let (plan, snap) = s.store.apply(&p.manifest)?;
    std::fs::write(s.store.manifest_path(), p.manifest.to_toml()).map_err(kur_core::Error::from)?;
    Ok(Json(json!({ "ok": true, "migration": plan, "snapshot": snap.map(|x| x.id) })))
}

#[derive(Deserialize)]
struct AskBody {
    question: String,
}

async fn agent_ask(State(s): State<Shared>, Json(b): Json<AskBody>) -> ApiResult {
    let m = s.manifest()?;
    let agent = s.agent()?;
    let a = agent.ask(&s.store, &m, &b.question).await?;
    Ok(Json(json!(a)))
}

/// Keep the desktop listener bound from address selection through shutdown.
pub async fn desktop_server(
    root: PathBuf,
    listener: tokio::net::TcpListener,
) -> anyhow::Result<()> {
    serve_local(router(Arc::new(AppState::new(root)?)), listener).await
}

/// Run the embedded app definition without the builder, AI or config endpoints.
pub async fn packaged_server(
    root: PathBuf,
    listener: tokio::net::TcpListener,
    definition: &str,
) -> anyhow::Result<()> {
    let state = Arc::new(AppState { packaged: true, ..AppState::new(root)? });
    let mut manifest = Manifest::from_toml(definition)?;
    manifest.app.theme.helper = "hidden".into();
    state.store.apply(&manifest)?;
    serve_local(data_routes().with_state(state), listener).await
}

async fn serve_local(app: Router, listener: tokio::net::TcpListener) -> anyhow::Result<()> {
    use axum::middleware::{from_fn, Next};
    use axum::extract::Request;
    let addr = listener.local_addr()?;
    anyhow::ensure!(addr.ip().is_loopback(), "Desktop requires loopback");
    let host = addr.to_string();
    let origin = format!("http://{host}");
    let app = app.layer(from_fn(
        move |req: Request, next: Next| {
            let headers = req.headers();
            let allowed = headers.get(header::HOST).is_some_and(|v| v == host.as_str())
                && headers.get(header::ORIGIN).is_none_or(|v| v == origin.as_str());
            async move {
                if allowed { next.run(req).await } else { StatusCode::FORBIDDEN.into_response() }
            }
        },
    ));
    axum::serve(listener, app).await?;
    Ok(())
}
