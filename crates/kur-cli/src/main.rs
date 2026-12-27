//! `kur` — describe the app you need; the AI assembles it from community configs.

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use kur_agent::{Agent, Proposal, Provider, ProviderConfig, Registry};
use kur_core::records::Ctx;
use kur_core::{script, store::Plan, Manifest, Store};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Parser)]
#[command(name = "kur", version, about = "Describe the app you need. AI builds it from community configs. Runs locally.")]
struct Cli {
    /// Project folder (contains app.toml and .kur/)
    #[arg(short, long, global = true, default_value = ".")]
    dir: PathBuf,
    /// Don't ask for confirmation
    #[arg(short, long, global = true)]
    yes: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Start a project from a template: kur init --template visa-agency
    Init {
        #[arg(short, long)]
        template: String,
    },
    /// Build a new app from your needs: kur new "I run a salon with 3 masters..."
    New { needs: Vec<String> },
    /// Change the app: kur change "add a field for passport photo"
    Change { request: Vec<String> },
    /// Ask a question about your data: kur ask "who hasn't paid?"
    Ask { question: Vec<String> },
    /// Open the app in your browser
    Serve {
        #[arg(short, long, default_value_t = 4317)]
        port: u16,
        /// Listen on all interfaces (e.g. to use from your phone on the same Wi-Fi)
        #[arg(long)]
        lan: bool,
    },
    /// Apply app.toml after you edited it by hand
    Apply,
    /// Show what applying app.toml would change
    Plan,
    /// Check a manifest for errors
    Validate { file: Option<PathBuf> },
    /// List or search templates: kur templates salon
    Templates { query: Vec<String> },
    /// Merge a shared part into this app: kur add expenses
    Add { id: String },
    /// Convert old fixed screens ([[view]]) into designed pages ([[page]])
    Upgrade,
    /// Copy this app's config into your template library so others can use it
    Publish {
        /// Template id, e.g. "tour-agency"
        id: String,
    },
    /// Run an action: kur run take_payment --id 3
    Run {
        action: String,
        #[arg(long)]
        id: Option<i64>,
    },
    /// List snapshots
    History,
    /// Restore a snapshot (default: the latest)
    Undo { id: Option<String> },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let rt = tokio::runtime::Runtime::new()?;
    let dir = cli.dir.clone();
    match cli.cmd {
        Cmd::Init { template } => {
            let reg = Registry::standard(Some(&dir));
            let t = reg.get(&template).with_context(|| {
                format!("no template `{template}`. Available: {}", reg.templates.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(", "))
            })?;
            if t.is_part() {
                bail!("`{template}` is a part, not a whole app. Start an app first, then: kur add {template}");
            }
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(&dir)?;
            if store.manifest_path().exists() && !cli.yes {
                bail!("app.toml already exists here (use --yes to overwrite)");
            }
            std::fs::write(store.manifest_path(), t.toml())?;
            store.apply(&t.manifest)?;
            println!("✓ Created `{}` in {}", t.manifest.app.name, dir.display());
            println!("  Next: kur serve --dir {}", dir.display());
        }
        Cmd::New { needs } => {
            let needs = text_or_stdin(needs, "Describe what your business needs (end with an empty line):")?;
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(&dir)?;
            if store.applied_manifest()?.is_some() && !cli.yes {
                bail!("there's already an app here. Use `kur change` or pick another --dir");
            }
            let agent = agent(&dir)?;
            let p = rt.block_on(agent.build(&needs))?;
            if confirm_proposal(&store, &p, cli.yes)? {
                apply_proposal(&store, &p)?;
                println!("  Next: kur serve --dir {}", dir.display());
            }
        }
        Cmd::Change { request } => {
            let request = text_or_stdin(request, "What should change?")?;
            let store = Store::open(&dir)?;
            let current = store.applied_manifest()?.context("no app here yet; run `kur new` or `kur init`")?;
            let agent = agent(&dir)?;
            let p = rt.block_on(agent.change(&current, &request))?;
            if confirm_proposal(&store, &p, cli.yes)? {
                apply_proposal(&store, &p)?;
            }
        }
        Cmd::Ask { question } => {
            let q = text_or_stdin(question, "Your question:")?;
            let store = Store::open(&dir)?;
            let m = store.applied_manifest()?.context("no app here yet")?;
            let agent = agent(&dir)?;
            let a = rt.block_on(agent.ask(&store, &m, &q))?;
            println!("{}", a.text);
        }
        Cmd::Serve { port, lan } => {
            std::fs::create_dir_all(&dir)?;
            let store = Store::open(&dir)?;
            if store.applied_manifest()?.is_none() {
                if store.manifest_path().exists() {
                    let m = store.load_manifest()?;
                    store.apply(&m)?;
                } else {
                    println!("· No app here yet: open the page to pick a template or describe your app.");
                }
            }
            let host = if lan { [0, 0, 0, 0] } else { [127, 0, 0, 1] };
            let addr = std::net::SocketAddr::from((host, port));
            println!("✓ Kur running at http://localhost:{port}  (Ctrl+C to stop)");
            if lan {
                println!("  Reachable from other devices on your network at http://<this-pc-ip>:{port}");
            }
            rt.block_on(kur_server::serve(dir, addr))?;
        }
        Cmd::Apply => {
            let store = Store::open(&dir)?;
            let m = store.load_manifest()?;
            let plan = store.plan(&m)?;
            let diff = kur_core::diff::diff(store.applied_manifest()?.as_ref(), &m);
            if diff.is_empty() && plan.is_empty() {
                println!("Nothing to apply.");
                return Ok(());
            }
            print_changes(&diff.summary, &plan);
            if cli.yes || ask_yes("Apply?")? {
                let (_, snap) = store.apply(&m)?;
                done(snap);
            }
        }
        Cmd::Plan => {
            let store = Store::open(&dir)?;
            let m = store.load_manifest()?;
            let diff = kur_core::diff::diff(store.applied_manifest()?.as_ref(), &m);
            print_changes(&diff.summary, &store.plan(&m)?);
        }
        Cmd::Validate { file } => {
            let path = file.unwrap_or_else(|| dir.join("app.toml"));
            let m = Manifest::from_toml(&std::fs::read_to_string(&path)?).map_err(|e| anyhow::anyhow!("{e}"))?;
            let issues = kur_core::validate::validate(&m);
            if issues.is_empty() {
                println!("✓ {} is valid", path.display());
            } else {
                for i in &issues {
                    println!("✗ {i}");
                }
                bail!("{} problem(s)", issues.len());
            }
        }
        Cmd::Templates { query } => {
            let reg = Registry::standard(Some(&dir));
            for e in &reg.errors {
                eprintln!("! {e}");
            }
            let q = query.join(" ");
            let list: Vec<_> = if q.is_empty() {
                reg.templates.iter().collect()
            } else {
                reg.search(&q, 10).into_iter().map(|(_, t)| t).collect()
            };
            if list.is_empty() {
                println!("No matching templates.");
            }
            for t in list {
                let kind = if t.is_part() { "part" } else { "app" };
                println!("{:<16} {:<5} {:<8} {}", t.id, kind, t.source, if t.is_part() { t.manifest.app.tags.join(", ") } else { t.manifest.app.description.clone() });
            }
        }
        Cmd::Add { id } => {
            let store = Store::open(&dir)?;
            let current = kur_core::upgrade::upgraded(&store.applied_manifest()?.context("no app here yet; run `kur new` or `kur init`")?);
            let reg = Registry::standard(Some(&dir));
            let t = reg.get(&id).with_context(|| format!("no config `{id}` (see `kur templates`)"))?;
            if !t.is_part() {
                bail!("`{id}` is a whole app, not a part. Use `kur init --template {id}` in a new folder");
            }
            let m = kur_core::patch::apply_part(&current, &t.raw).map_err(|e| anyhow::anyhow!(e))?;
            if let Err(issues) = kur_core::store::ensure_valid(&m) {
                for i in &issues {
                    println!("✗ {i}");
                }
                bail!("merging `{id}` leaves {} problem(s); ask the helper instead: kur change \"add {id}\"", issues.len());
            }
            let diff = kur_core::diff::diff(Some(&current), &m);
            print_changes(&diff.summary, &store.plan(&m)?);
            if cli.yes || ask_yes("Merge it?")? {
                let (_, snap) = store.apply(&m)?;
                std::fs::write(store.manifest_path(), m.to_toml())?;
                done(snap);
                println!("  Link it from your navigation, or ask: kur change \"put {id} in the menu\"");
            }
        }
        Cmd::Upgrade => {
            let store = Store::open(&dir)?;
            let m = store.load_manifest()?;
            if m.views.is_empty() {
                println!("Already uses pages. Nothing to do.");
                return Ok(());
            }
            let u = kur_core::upgrade::upgraded(&m);
            print_changes(&kur_core::diff::diff(Some(&m), &u).summary, &store.plan(&u)?);
            if cli.yes || ask_yes("Rewrite app.toml with pages?")? {
                let (_, snap) = store.apply(&u)?;
                std::fs::write(store.manifest_path(), u.to_toml())?;
                done(snap);
            }
        }
        Cmd::Publish { id } => {
            let store = Store::open(&dir)?;
            let m = store.applied_manifest()?.context("no app here yet")?;
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).context("no home dir")?;
            let dest = PathBuf::from(home).join(".kur").join("templates").join(&id);
            std::fs::create_dir_all(&dest)?;
            std::fs::write(dest.join("app.toml"), std::fs::read_to_string(store.manifest_path()).unwrap_or_else(|_| m.to_toml()))?;
            println!("✓ Saved to {}", dest.display());
            println!("  Only the app config is copied, never your data.");
            println!("  To share it: open a pull request adding this folder to the community templates repo.");
        }
        Cmd::Run { action, id } => {
            let store = Store::open(&dir)?;
            let m = Rc::new(store.applied_manifest()?.context("no app here yet")?);
            let a = m.action(&action).with_context(|| format!("no action `{action}`"))?.clone();
            let out = store.with_tx(|c| script::run_action(&Ctx::new(c.clone(), m.clone()), &a, id))?;
            for msg in &out.messages {
                println!("• {msg}");
            }
            if !out.result.is_null() {
                println!("{}", serde_json::to_string_pretty(&out.result)?);
            }
        }
        Cmd::History => {
            let store = Store::open(&dir)?;
            for s in store.snapshots()? {
                println!("{}  {:>8} bytes", s.id, s.size);
            }
        }
        Cmd::Undo { id } => {
            let store = Store::open(&dir)?;
            let id = match id {
                Some(i) => i,
                None => store.snapshots()?.last().map(|s| s.id.clone()).context("no snapshots yet")?,
            };
            if cli.yes || ask_yes(&format!("Restore snapshot {id}? (current state is saved first)"))? {
                let backup = store.rollback(&id)?;
                println!("✓ Restored {id}. Previous state saved as {}", backup.id);
            }
        }
    }
    Ok(())
}

fn agent(dir: &Path) -> Result<Agent> {
    let cfg = ProviderConfig::load(Some(dir));
    let provider = Provider::from_config(cfg)?;
    eprintln!("· model: {}", provider.describe());
    let mut a = Agent::new(provider, Registry::standard(Some(dir)));
    a.on_progress = Some(Box::new(|s| eprintln!("· {}", s.replace('\n', "\n  "))));
    Ok(a)
}

fn text_or_stdin(words: Vec<String>, prompt: &str) -> Result<String> {
    if !words.is_empty() {
        return Ok(words.join(" "));
    }
    eprintln!("{prompt}");
    let mut out = String::new();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() && !out.is_empty() {
            break;
        }
        out.push_str(&line);
        out.push('\n');
    }
    if out.trim().is_empty() {
        bail!("nothing entered");
    }
    Ok(out)
}

fn print_changes(summary: &[String], plan: &Plan) {
    println!("\nChanges:");
    for s in summary {
        println!("  {s}");
    }
    if !plan.steps.is_empty() {
        println!("Database:");
        for s in &plan.steps {
            println!("  {s}");
        }
    }
    for n in &plan.notes {
        println!("  note: {n}");
    }
}

fn confirm_proposal(store: &Store, p: &Proposal, yes: bool) -> Result<bool> {
    if !p.templates.is_empty() {
        println!("\nBuilt from: {}", p.templates.join(", "));
    }
    print_changes(&p.diff.summary, &store.plan(&p.manifest)?);
    if yes {
        return Ok(true);
    }
    loop {
        print!("\nApply? [y]es / [n]o / [d]iff: ");
        std::io::stdout().flush()?;
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        match s.trim() {
            "y" | "yes" => return Ok(true),
            "d" | "diff" => println!("{}", p.diff.text),
            _ => {
                println!("Discarded.");
                return Ok(false);
            }
        }
    }
}

fn apply_proposal(store: &Store, p: &Proposal) -> Result<()> {
    let (_, snap) = store.apply(&p.manifest)?;
    std::fs::write(store.manifest_path(), p.manifest.to_toml())?;
    done(snap);
    Ok(())
}

fn done(snap: Option<kur_core::store::Snapshot>) {
    match snap {
        Some(s) => println!("✓ Applied. Snapshot {} saved (undo: kur undo {})", s.id, s.id),
        None => println!("✓ Already up to date."),
    }
}

fn ask_yes(q: &str) -> Result<bool> {
    print!("{q} [y/N]: ");
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(matches!(s.trim(), "y" | "yes"))
}
