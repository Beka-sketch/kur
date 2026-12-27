//! v0.1 -> v0.2: turn fixed `[[view]]` screens into composed `[[page]]`s,
//! so old apps keep working and can then be redesigned by the AI.

use crate::manifest::*;

fn label(name: &str, l: &str) -> String {
    if !l.is_empty() {
        return l.to_string();
    }
    let s = name.replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

fn filter_where(t: &toml::Table) -> Vec<String> {
    t.iter()
        .map(|(k, v)| {
            let v = match v {
                toml::Value::String(s) if s.contains(',') => format!("'{s}'"),
                toml::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            format!("{k} = {v}")
        })
        .collect()
}

/// `{alias.field}` with the right formatting for its type.
fn show(alias: &str, f: &Field) -> String {
    match f.kind {
        FieldType::Ref => format!("{{{alias}.{}__label}}", f.name),
        FieldType::Money => format!("{{{alias}.{}|money}}", f.name),
        FieldType::Date => format!("{{{alias}.{}|date}}", f.name),
        FieldType::Datetime => format!("{{{alias}.{}|datetime}}", f.name),
        _ => format!("{{{alias}.{}}}", f.name),
    }
}

fn view_page(m: &Manifest, v: &View) -> Page {
    let title = label(&v.name, &v.label);
    let ui = match v.kind {
        ViewKind::Dashboard => {
            let stats: String = v
                .stats
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let agg = match (s.agg.as_str(), &s.field) {
                        ("sum" | "avg", Some(f)) => format!("{}:{f}", s.agg),
                        _ => "count".into(),
                    };
                    let w = filter_where(&s.filter);
                    let w = if w.is_empty() { String::new() } else { format!(" where=\"{}\"", esc(&w.join(", "))) };
                    format!(
                        "    <stat label=\"{}\" from=\"{}\" agg=\"{agg}\"{w} enter=\"rise\" delay=\"{}\"/>\n",
                        esc(&s.label),
                        s.entity,
                        i * 60
                    )
                })
                .collect();
            format!("<stack gap=\"lg\">\n  <heading>{}</heading>\n  <grid min=\"sm\">\n{stats}  </grid>\n</stack>", esc(&title))
        }
        kind => {
            let ename = v.entity.clone().unwrap_or_default();
            let Some(e) = m.entity(&ename) else {
                return Page { name: v.name.clone(), title, params: vec![], layout: None, ui: "<empty text=\"Missing entity\"/>".into() };
            };
            let a = &e.name;
            let mut w = filter_where(&v.filter);
            let sort = v.sort.as_ref().map(|s| format!(" sort=\"{s}\"")).unwrap_or_default();
            let head = |search: bool| {
                format!(
                    "  <row align=\"center\">\n    <heading>{}</heading>\n    <spacer/>\n{}    <button variant=\"primary\" icon=\"plus\" new=\"{a}\">New</button>\n  </row>\n",
                    esc(&title),
                    if search { "    <search bind=\"state.q\" placeholder=\"Search\"/>\n" } else { "" }
                )
            };
            match kind {
                ViewKind::Table => {
                    w.push("* ~ {state.q}".into());
                    let cols = if v.columns.is_empty() { String::new() } else { format!(" columns=\"{}\"", v.columns.join(",")) };
                    format!(
                        "<stack gap=\"md\">\n{}  <table from=\"{a}\" where=\"{}\"{sort}{cols} inspect=\"{a}:{{{a}.id}}\"/>\n</stack>",
                        head(true),
                        esc(&w.join(", "))
                    )
                }
                ViewKind::Kanban => {
                    let g = v.group_by.clone().unwrap_or_default();
                    let disp = e.display_field().unwrap_or("id").to_string();
                    let title_b = e.field(&disp).map(|f| show(a, f)).unwrap_or(format!("#{{{a}.id}}"));
                    let others: Vec<String> = e.fields.iter().filter(|f| f.name != g && f.name != disp && f.kind != FieldType::Longtext).take(2).map(|f| show(a, f)).collect();
                    let wattr = if w.is_empty() { String::new() } else { format!(" where=\"{}\"", esc(&w.join(", "))) };
                    format!(
                        "<stack gap=\"md\">\n{}  <board from=\"{a}\" group=\"{g}\"{wattr}{sort}>\n    <card hover=\"lift\" inspect=\"{a}:{{{a}.id}}\">\n      <text weight=\"medium\">{title_b}</text>\n      <text size=\"sm\" muted>{}</text>\n    </card>\n  </board>\n</stack>",
                        head(false),
                        others.join(" · ")
                    )
                }
                ViewKind::Calendar => {
                    let d = v.date_field.clone().unwrap_or_default();
                    let wattr = if w.is_empty() { String::new() } else { format!(" where=\"{}\"", esc(&w.join(", "))) };
                    format!("<stack gap=\"md\">\n{}  <calendar from=\"{a}\" date=\"{d}\"{wattr} inspect=\"{a}:{{{a}.id}}\"/>\n</stack>", head(false))
                }
                ViewKind::Dashboard => unreachable!(),
            }
        }
    };
    Page { name: v.name.clone(), title, params: vec![], layout: Some("shell".into()), ui }
}

/// If the app still uses v0.1 views, return a copy with equivalent pages
/// (a sidebar `shell` layout plus one page per view). Otherwise unchanged.
pub fn upgraded(m: &Manifest) -> Manifest {
    if !m.pages.is_empty() || m.views.is_empty() {
        return m.clone();
    }
    let mut out = m.clone();
    let links: String = m
        .views
        .iter()
        .map(|v| {
            let icon = if crate::ui::ICONS.contains(&v.icon.as_str()) { v.icon.as_str() } else { "list" };
            format!("      <link go=\"{}\" icon=\"{icon}\">{}</link>\n", v.name, esc(&label(&v.name, &v.label)))
        })
        .collect();
    let mut name = "shell".to_string();
    while m.views.iter().any(|v| v.name == name) {
        name.push('_');
    }
    out.pages.push(Page {
        name: name.clone(),
        title: String::new(),
        params: vec![],
        layout: None,
        ui: format!(
            "<split side=\"left\" size=\"sm\">\n  <stack gap=\"md\" pad=\"md\" surface=\"panel\" sticky>\n    <row align=\"center\" gap=\"sm\" pad=\"sm\">\n      <avatar name=\"{{app.name}}\" size=\"sm\"/>\n      <text weight=\"bold\">{{app.name}}</text>\n    </row>\n    <nav variant=\"sidebar\">\n{links}    </nav>\n  </stack>\n  <stack pad=\"lg\" gap=\"lg\" enter=\"fade\">\n    <slot/>\n  </stack>\n</split>"
        ),
    });
    for v in &m.views {
        let mut p = view_page(m, v);
        p.layout = Some(name.clone());
        out.pages.push(p);
    }
    out.app.home = out.app.home.clone().or_else(|| m.views.first().map(|v| v.name.clone()));
    out.views.clear();
    out
}
