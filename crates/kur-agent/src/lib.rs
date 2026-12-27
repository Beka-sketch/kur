//! # kur-agent
//!
//! Turns plain-language needs into a validated app:
//! 1. search the shared configs (templates and parts) for what matches,
//! 2. ask the LLM to plan, then combine/adapt them and design every page,
//! 3. parse + validate (data, logic and every block/binding/link of the UI);
//!    on failure the model gets the exact problems and answers with a fixing patch,
//! 4. return a proposal (manifest + readable diff) for the user to approve.
//!
//! Changes to an existing app are patches (see `kur_core::patch`), so the model
//! only writes what changes and can't accidentally drop the rest.
//! The agent never touches the database. Applying is the caller's job,
//! after the user approves, via `kur_core::Store::apply` (which snapshots first).

pub mod provider;
pub mod registry;

use anyhow::{anyhow, Result};
use kur_core::diff::{diff, ManifestDiff};
use kur_core::records::Ctx;
use kur_core::{patch, script, upgrade, validate, Manifest, Store};
pub use provider::{Msg, Provider, ProviderConfig};
pub use registry::{Registry, Template};
use serde::Serialize;
use std::rc::Rc;

const SPEC_SRC: &str = include_str!("../../../docs/SPEC.md");

/// The spec the model reads, with the block catalog generated from the code.
pub fn spec() -> String {
    SPEC_SRC.replace("{{CATALOG}}", &kur_core::ui::catalog_markdown()).replace("{{ICONS}}", &kur_core::ui::ICONS.join(", "))
}

#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    pub manifest: Manifest,
    /// The complete resulting app.toml.
    pub toml: String,
    /// What the model wrote (a whole app, or a patch).
    pub patch: String,
    pub diff: ManifestDiff,
    /// The model's plan ("thinking"), shown to the user.
    pub plan: String,
    /// Templates offered to the model as building blocks.
    pub templates: Vec<String>,
    pub attempts: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Answer {
    pub text: String,
    pub code: String,
    pub data: serde_json::Value,
}

pub type Progress = Box<dyn Fn(&str) + Send + Sync>;

pub struct Agent {
    pub provider: Provider,
    pub registry: Registry,
    pub max_attempts: usize,
    pub on_progress: Option<Progress>,
}

const ARCHITECT: &str = r#"You are Kur's app architect AND its interface designer. You build business apps as ONE app manifest (TOML) following the spec below. Kur has no premade screens or layouts: you compose every page from building blocks, so the app looks and flows the way THIS business works.

How to work:
1. Read the user's needs. Look at the shared configs (community templates/parts). Reuse what fits: copy entities, actions, hooks and page ideas, rename and adapt them, fix what doesn't match this business.
2. Write custom Rhai logic (actions/hooks) only where configs don't cover a need. Keep scripts short; declare exactly the entities they read/write.
3. Use `money` for prices/amounts, `enum` for statuses.
4. Design the interface:
   - Start from the user's daily job, not from the tables. The home page answers "what needs my attention now?" (today's bookings, unpaid, low stock...), with the main action one tap away.
   - Pick navigation that suits the app: sidebar for many sections, top tabs or pills for a few, a bottom bar for phone-first work, none for a single-purpose tool. Put it in a layout page with <slot/>.
   - Give each important record a detail page (params = ["id"]) that shows its related records, and link to it from lists (`go`/`open`). Use `inspect` for quick looks at minor records.
   - Prefer cards and lists with clear hierarchy (heading > text > muted details > badges) over raw tables; use <table> for dense data, <board> for stages, <calendar> for dates, <stat>/<chart> for numbers.
   - Choose a theme that fits the business (accent color, radius, density, font). Use motion with purpose: `enter` on sections, `hover="lift"` on clickable cards.
   - Make it work on phones: rows wrap, split stacks, `hide="mobile"` for secondary columns.
5. Labels and all visible text in the user's language. Identifiers (`name` fields, entity/field names) stay snake_case English.

Output format, exactly:
<plan>
3-8 short lines: what the business needs, which configs you reuse, the screens and navigation you designed, what logic you added.
</plan>
```toml
(the COMPLETE app.toml)
```
"#;

const CHANGE_RULES: &str = r#"
You are now CHANGING an existing app. Write a PATCH, not the whole file:
- Only the items you add or change. Items merge by `name`: keys you give replace, keys you omit stay. For a page you redesign, give its full new `ui`.
- To remove something: [[remove]] with page/action/hook/entity/view = "name", or field = "entity.field".
- Keep every existing entity and field name unless asked to change it. Data lives in them. To rename a field, set the new `name` with `renamed_from = "<old>"` and remove the old field.
- Change as little as the request needs; keep the app's existing look unless asked to restyle it.
- If the app still uses old [[view]] screens, they have already been converted to the [[page]]s shown below; patch those pages.

Output format, exactly:
<plan>
1-5 short lines: what you change and why.
</plan>
```toml
(the patch)
```
"#;

const FIX_RULES: &str = "Answer with a PATCH (only the items that need fixing, merged by `name`; give a page's full `ui` when you fix it) in one ```toml block, after a one-line <plan>.";

const ASK_RULES: &str = r#"You answer questions about a business's data. Write a short read-only Rhai script that computes the answer, using the script API from the spec (get, find, all, count, today, days_between, ...). The script's last expression is its result (a number, string, map or array of maps; keep arrays short and only include useful fields). You may not insert or update.

Output exactly one ```rhai block and nothing else."#;

fn extract_block(text: &str, lang: &str) -> Option<String> {
    let start_tag = format!("```{lang}");
    let start = text.find(&start_tag).map(|i| i + start_tag.len()).or_else(|| text.find("```").map(|i| i + 3))?;
    let rest = &text[start..];
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    let end = rest.find("\n```").map(|e| e + 1).or_else(|| rest.find("```")).unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

fn extract_plan(text: &str) -> String {
    match (text.find("<plan>"), text.find("</plan>")) {
        (Some(a), Some(b)) if b > a => text[a + 6..b].trim().to_string(),
        _ => String::new(),
    }
}

fn issue_list(m: &Manifest) -> Vec<String> {
    validate::validate(m).iter().map(|i| format!("- {i}")).collect()
}

impl Agent {
    pub fn new(provider: Provider, registry: Registry) -> Self {
        Self { provider, registry, max_attempts: 4, on_progress: None }
    }

    fn progress(&self, s: &str) {
        if let Some(f) = &self.on_progress {
            f(s);
        }
    }

    fn template_context(&self, query: &str) -> (String, Vec<String>) {
        let hits = self.registry.search(query, 3);
        if hits.is_empty() {
            return ("(no matching configs; design from scratch)".into(), vec![]);
        }
        let mut s = String::new();
        let mut ids = vec![];
        for (score, t) in hits {
            let kind = if t.is_part() { "part (a patch you can merge in)" } else { "app" };
            s.push_str(&format!("\n### `{}`: {kind}, match score {score}\n```toml\n{}\n```\n", t.id, t.toml()));
            ids.push(t.id.clone());
        }
        (s, ids)
    }

    /// Build a new app from a description of needs.
    pub async fn build(&self, needs: &str) -> Result<Proposal> {
        self.progress("Searching shared configs...");
        let (ctx, ids) = self.template_context(needs);
        if !ids.is_empty() {
            self.progress(&format!("Found: {}", ids.join(", ")));
        }
        let system = format!("{ARCHITECT}\n\n# SPEC\n{}", spec());
        let first = format!("# Shared configs that may help\n{ctx}\n\n# What the user needs\n{needs}");
        self.generate(&system, first, None, ids).await
    }

    /// Change an existing app according to a request.
    pub async fn change(&self, current: &Manifest, request: &str) -> Result<Proposal> {
        let current = upgrade::upgraded(current);
        self.progress("Searching shared configs...");
        let (ctx, ids) = self.template_context(&format!("{request} {}", current.app.tags.join(" ")));
        let system = format!("{ARCHITECT}\n{CHANGE_RULES}\n\n# SPEC\n{}", spec());
        let first = format!(
            "# Current app.toml\n```toml\n{}\n```\n\n# Shared configs that may help\n{ctx}\n\n# Requested change\n{request}",
            current.to_toml()
        );
        self.generate(&system, first, Some(&current), ids).await
    }

    /// Ask, parse, validate; on problems ask for a fixing patch on top of the last good parse.
    async fn generate(&self, system: &str, first: String, current: Option<&Manifest>, ids: Vec<String>) -> Result<Proposal> {
        let mut msgs = vec![Msg::user(first)];
        let mut last_err = String::new();
        // The latest manifest that parsed (it may still have validation issues).
        let mut draft: Option<Manifest> = None;
        let mut written = String::new();
        let mut plan = String::new();
        for attempt in 1..=self.max_attempts {
            self.progress(if attempt == 1 { "Designing..." } else { "Fixing problems..." });
            let reply = self.provider.complete(system, &msgs).await?;
            let p = extract_plan(&reply);
            if attempt == 1 && !p.is_empty() {
                plan = p;
                self.progress(&format!("Plan:\n{plan}"));
            }
            let problems = match extract_block(&reply, "toml") {
                None => "I couldn't find a ```toml block. Answer with one ```toml block.".to_string(),
                Some(src) => {
                    // Fix-ups patch the draft; the first answer patches the current app (or is a whole new app).
                    let merged = match (&draft, current) {
                        (Some(d), _) => patch::apply(d, &src),
                        (None, Some(c)) => patch::apply(c, &src),
                        (None, None) => patch::from_scratch(&src),
                    };
                    match merged {
                        Err(e) => format!("That TOML can't be used: {e}\n{FIX_RULES}"),
                        Ok(m) => {
                            if !written.is_empty() {
                                written.push_str("\n\n# --- fix ---\n");
                            }
                            written.push_str(&src);
                            let issues = issue_list(&m);
                            if issues.is_empty() {
                                self.progress("Valid app.");
                                return Ok(Proposal {
                                    diff: diff(current, &m),
                                    toml: m.to_toml(),
                                    patch: written,
                                    manifest: m,
                                    plan,
                                    templates: ids,
                                    attempts: attempt,
                                });
                            }
                            draft = Some(m);
                            format!("The app has these problems:\n{}\n{FIX_RULES}", issues.join("\n"))
                        }
                    }
                }
            };
            self.progress(&format!("Attempt {attempt} rejected: {}", problems.lines().nth(1).or(problems.lines().next()).unwrap_or("")));
            last_err = problems.clone();
            msgs.push(Msg::assistant(reply));
            msgs.push(Msg::user(problems));
        }
        Err(anyhow!("couldn't produce a valid app after {} attempts. Last problem:\n{last_err}", self.max_attempts))
    }

    /// Answer a question about the data by writing and running a read-only script.
    pub async fn ask(&self, store: &Store, manifest: &Manifest, question: &str) -> Result<Answer> {
        let system = format!("{ASK_RULES}\n\n# SPEC\n{}", spec());
        let mut msgs = vec![Msg::user(format!(
            "# app.toml\n```toml\n{}\n```\nToday is {}.\n\n# Question\n{question}",
            manifest.to_toml(),
            kur_core::now()
        ))];
        for _ in 0..3 {
            self.progress("Thinking...");
            let reply = self.provider.complete(&system, &msgs).await?;
            let code = extract_block(&reply, "rhai").unwrap_or_default();
            // Run synchronously; nothing non-Send is held across an await.
            let run = {
                let m = Rc::new(manifest.clone());
                store.with_tx(|c| script::run_readonly(&Ctx::new(c.clone(), m), &code))
            };
            match run {
                Ok(out) => {
                    self.progress("Summarizing...");
                    let data = out.result;
                    let summary = self
                        .provider
                        .complete(
                            "Answer the user's question in 1-3 short sentences using the computed result. Same language as the question. No code.",
                            &[Msg::user(format!("Question: {question}\nResult: {data}"))],
                        )
                        .await?;
                    return Ok(Answer { text: summary.trim().to_string(), code, data });
                }
                Err(e) => {
                    msgs.push(Msg::assistant(reply));
                    msgs.push(Msg::user(format!("The script failed: {e}\nFix it. Output one ```rhai block.")));
                }
            }
        }
        Err(anyhow!("couldn't compute an answer"))
    }
}
