// Kur renderer. Draws AI-designed pages from building blocks.
// Kur has no layout of its own: every screen comes from the app's [[page]] markup,
// compiled by the server into a tree of { t: block, a: attributes, w: where, c: children }.
// No build step.
"use strict";

const $ = (s, el = document) => el.querySelector(s);
const esc = (v) => String(v ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const h = (tag, cls, html) => { const e = document.createElement(tag); if (cls) e.className = cls; if (html != null) e.innerHTML = html; return e; };

// ---------------------------------------------------------------- icons
const ICONS = {
  home: '<path d="M3 10.5 12 3l9 7.5V21h-6v-6H9v6H3z"/>',
  users: '<circle cx="9" cy="8" r="4"/><path d="M2 21c0-4 3-6 7-6s7 2 7 6M16 4a4 4 0 0 1 0 8M22 21c0-3-2-5-4-5.5"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4 4-6 8-6s8 2 8 6"/>',
  calendar: '<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M8 3v4M16 3v4"/>',
  box: '<path d="M3 7.5 12 3l9 4.5v9L12 21l-9-4.5zM3 7.5 12 12l9-4.5M12 12v9"/>',
  chart: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>',
  file: '<path d="M14 3H6v18h12V7zM14 3v4h4"/>',
  card: '<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M2 10h20"/>',
  star: '<path d="m12 3 2.8 5.8 6.2.9-4.5 4.4 1 6.3L12 17.5 6.5 20.4l1-6.3L3 9.7l6.2-.9z"/>',
  list: '<path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"/>',
  truck: '<path d="M2 6h12v10H2zM14 10h4l4 4v2h-8z"/><circle cx="6" cy="18" r="2"/><circle cx="18" cy="18" r="2"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  check: '<path d="m4 12 5 5L20 6"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  bell: '<path d="M6 16V11a6 6 0 1 1 12 0v5l2 2H4zM10 21h4"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9 7 7M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1"/>',
  phone: '<path d="M5 3h4l2 5-3 2a11 11 0 0 0 6 6l2-3 5 2v4a2 2 0 0 1-2 2A17 17 0 0 1 3 5a2 2 0 0 1 2-2"/>',
  mail: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m3 7 9 6 9-6"/>',
  map: '<path d="M12 21s-7-6.5-7-12a7 7 0 0 1 14 0c0 5.5-7 12-7 12z"/><circle cx="12" cy="9" r="2.5"/>',
  tag: '<path d="M3 12V3h9l9 9-9 9z"/><circle cx="7.5" cy="7.5" r="1.5"/>',
  cart: '<path d="M3 4h2l2.5 11h11L21 7H6.2"/><circle cx="9" cy="19" r="1.5"/><circle cx="17" cy="19" r="1.5"/>',
  cash: '<rect x="2" y="6" width="20" height="12" rx="2"/><circle cx="12" cy="12" r="3"/><path d="M6 9v.01M18 15v.01"/>',
  heart: '<path d="M12 20s-8-5-8-11a4.5 4.5 0 0 1 8-2.8A4.5 4.5 0 0 1 20 9c0 6-8 11-8 11z"/>',
  bolt: '<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>',
  book: '<path d="M4 4h7a3 3 0 0 1 3 3v13a2 2 0 0 0-2-2H4zM20 4h-5a3 3 0 0 0-3 3"/><path d="M20 4v14h-6"/>',
  briefcase: '<rect x="3" y="7" width="18" height="13" rx="2"/><path d="M9 7V4h6v3M3 13h18"/>',
  flag: '<path d="M5 21V4h11l-2 4 2 4H5"/>',
  image: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="m21 17-5-5-8 8"/>',
  chat: '<path d="M4 5h16v11H9l-5 4z"/>',
  arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  back: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  edit: '<path d="M4 20h4L19 9l-4-4L4 16zM14 6l4 4"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
  filter: '<path d="M3 5h18l-7 8v6l-4 2v-8z"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
  lock: '<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
  sparkle: '<path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6"/>',
};
const icon = (n, cls = "ic") => `<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[n] || ICONS.sparkle}</svg>`;

// ---------------------------------------------------------------- app state
const S = {
  m: null, pages: {}, home: null,
  route: { page: null, params: {} },
  state: {},          // page-local state (search boxes, tabs, filters)
  sheet: null,        // { page, params } shown in the side sheet
  sorts: {},          // table sort overrides
  cal: {},            // calendar months
  mode: "ask",
};
let moneyFmt = new Intl.NumberFormat(undefined, { style: "currency", currency: "USD" });

async function api(path, opts = {}) {
  const res = await fetch(path, {
    method: opts.method || "GET",
    headers: opts.body ? { "content-type": "application/json" } : {},
    body: opts.body ? JSON.stringify(opts.body) : undefined,
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || res.statusText);
  return data;
}

function toast(html, bad = false, ms = 3500) {
  const t = h("div", "toast" + (bad ? " bad" : ""), html);
  $("#toasts").append(t);
  if (ms) setTimeout(() => t.remove(), ms);
  return t;
}

// ---------------------------------------------------------------- manifest helpers
const entity = (n) => S.m.entity.find((e) => e.name === n);
const fieldOf = (e, n) => e && e.field.find((f) => f.name === n);
const label = (x) => x.label || x.name.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());
const displayField = (e) => e.display || (e.field.find((f) => f.type === "text") || {}).name;
const titleOf = (e, r) => {
  const d = displayField(e), f = fieldOf(e, d);
  return (d ? (f && f.type === "ref" ? r[d + "__label"] : r[d]) : null) ?? `#${r.id}`;
};
function normalize(m) {
  for (const k of ["entity", "page", "action", "hook"]) m[k] ||= [];
  m.entity.forEach((e) => { e.field ||= []; e.field.forEach((f) => (f.options ||= [])); });
  m.app.theme ||= {};
  return m;
}

// ---------------------------------------------------------------- values, bindings, formatting
const pad2 = (n) => String(n).padStart(2, "0");
const isoDay = (d) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
const todayIso = () => isoDay(new Date());
const nowIso = () => { const d = new Date(); return `${isoDay(d)}T${pad2(d.getHours())}:${pad2(d.getMinutes())}`; };
const parseDate = (v) => { const s = String(v); return new Date(s.length <= 10 ? s + "T00:00" : s.replace(" ", "T")); };

function fmtDate(v, withTime) {
  const d = parseDate(v);
  if (isNaN(d)) return String(v);
  const o = { day: "numeric", month: "short" };
  if (d.getFullYear() !== new Date().getFullYear()) o.year = "numeric";
  let s = d.toLocaleDateString(undefined, o);
  if (withTime && String(v).length > 10) s += " " + d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  return s;
}
function ago(v) {
  const d = parseDate(v), s = (Date.now() - d) / 1000;
  const rtf = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
  for (const [u, n] of [["year", 31536000], ["month", 2592000], ["week", 604800], ["day", 86400], ["hour", 3600], ["minute", 60]])
    if (Math.abs(s) >= n) return rtf.format(-Math.round(s / n), u);
  return rtf.format(0, "minute");
}

function applyFilter(v, name, arg) {
  if (name === "default") return v === null || v === undefined || v === "" ? arg ?? "" : v;
  if (v === null || v === undefined || v === "") return "";
  switch (name) {
    case "money": return moneyFmt.format(+v);
    case "number": return (+v).toLocaleString();
    case "percent": return Math.round(+v * (Math.abs(+v) <= 1 ? 100 : 1)) + "%";
    case "date": return fmtDate(v, false);
    case "datetime": return fmtDate(v, true);
    case "time": { const d = parseDate(v); return isNaN(d) ? String(v) : d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }); }
    case "ago": return ago(v);
    case "upper": return String(v).toUpperCase();
    case "lower": return String(v).toLowerCase();
  }
  return v;
}

// Scope: { vars: {alias: record|group}, types: {alias: entityName} }
const rootScope = () => ({ vars: {}, types: {} });
const withVar = (scope, alias, value, ent) => ({ vars: { ...scope.vars, [alias]: value }, types: { ...scope.types, [alias]: ent } });

function resolve(path, scope) {
  path = path.trim();
  if (/^-?\d+(\.\d+)?$/.test(path)) return { v: +path };
  const [root, ...rest] = path.split(".");
  const key = rest.join(".");
  switch (root) {
    case "today": return { v: todayIso() };
    case "now": return { v: nowIso() };
    case "params": return { v: S.ctxParams?.[key] };
    case "state": return { v: S.state[key] };
    case "app": return { v: S.m.app[key] };
  }
  const obj = scope.vars[root];
  if (obj === undefined) return { v: undefined };
  const ent = scope.types[root] && entity(scope.types[root]);
  return { v: obj?.[key], f: fieldOf(ent, key), row: obj };
}

// Default look for a field when no filter is given.
function auto(r) {
  const { v, f, row } = r;
  if (v === null || v === undefined) return "";
  if (!f) return v;
  switch (f.type) {
    case "money": return moneyFmt.format(+v);
    case "date": return fmtDate(v, false);
    case "datetime": return fmtDate(v, true);
    case "bool": return v ? "✓" : "—";
    case "ref": return row?.[f.name + "__label"] ?? "#" + v;
  }
  return v;
}

function evalBinding(expr, scope, raw) {
  const [p, ...filters] = expr.split("|");
  const r = resolve(p, scope);
  if (!filters.length) return raw ? r.v : auto(r);
  let v = r.v;
  for (const fl of filters) { const i = fl.indexOf(":"); v = applyFilter(v, (i < 0 ? fl : fl.slice(0, i)).trim(), i < 0 ? undefined : fl.slice(i + 1)); }
  return v;
}

/** Fill `{...}` bindings. raw: a lone binding returns the raw value (numbers, ids). */
function interp(str, scope, raw = false) {
  if (str == null) return str;
  const s = String(str);
  const lone = s.match(/^\{([^{}]+)\}$/);
  if (lone) return evalBinding(lone[1], scope, raw);
  return s.replace(/\{([^{}]+)\}/g, (_, e) => { const v = evalBinding(e, scope, raw); return v === null || v === undefined ? "" : v; });
}

function evalTest(test, scope) {
  let t = test.trim(), neg = false;
  if (t.startsWith("!")) { neg = true; t = t.slice(1); }
  const m = t.match(/^(.+?)\s*(==|!=|>=|<=|>|<|=)\s*(.*)$/);
  const val = (x) => (x.match(/^\{.*\}$/) ? interp(x, scope, true) : resolve(x, scope).v);
  let out;
  if (!m) { const v = val(t); out = !(v === null || v === undefined || v === "" || v === false || v === 0); }
  else {
    const a = val(m[1].trim());
    let b = m[3].trim().replace(/^['"]|['"]$/g, "");
    b = /\{/.test(b) ? interp(b, scope, true) : b === "today" ? todayIso() : b === "empty" ? "" : b;
    const num = (x) => (x !== "" && x !== null && !isNaN(+x) ? +x : x);
    const A = a === null || a === undefined ? "" : num(typeof a === "boolean" ? String(a) : a), B = num(b);
    switch (m[2]) {
      case "==": case "=": out = String(A) === String(B); break;
      case "!=": out = String(A) !== String(B); break;
      case ">": out = A > B; break; case ">=": out = A >= B; break;
      case "<": out = A < B; break; case "<=": out = A <= B; break;
    }
  }
  return neg ? !out : out;
}

// ---------------------------------------------------------------- data
let pass = new Map(); // per-render request cache
function query(node, scope, extra = {}) {
  const a = node.a;
  const where = (node.w || [])
    .map((c) => ({ f: c.f, op: c.op, v: /\{/.test(c.v) ? interp(c.v, scope, true) : c.v }))
    .filter((c) => c.v !== undefined && c.v !== null && String(c.v).trim() !== "");
  const body = { from: a.from, where, sort: extra.sort ?? a.sort, limit: a.limit ? +a.limit : undefined, group: a.group, agg: extra.agg ?? a.agg };
  const key = JSON.stringify(body);
  if (!pass.has(key)) pass.set(key, api("/api/data", { method: "POST", body }));
  return pass.get(key);
}

// ---------------------------------------------------------------- common attributes
const STYLE_CLASS = { gap: "g", pad: "p", align: "al", justify: "jc", width: "w", surface: "sf", tone: "tn", radius: "rd", hide: "hide" };
function decorate(dom, node, scope, { acts = true } = {}) {
  const a = node.a || {};
  for (const [k, p] of Object.entries(STYLE_CLASS)) if (a[k]) dom.classList.add(`${p}-${a[k]}`);
  for (const k of ["grow", "wrap", "sticky", "center"]) if (a[k] && a[k] !== "false") dom.classList.add(k);
  if (a.enter && a.enter !== "none") { dom.classList.add("enter", "en-" + a.enter); if (a.delay) dom.style.animationDelay = (+a.delay || 0) + "ms"; }
  if (a.hover && a.hover !== "none") dom.classList.add("hv-" + a.hover);
  // Decorative images stay offline, even when a field supplies the image.
  if (a.background && ["stack", "row", "card"].includes(node.t)) {
    const src = String(interp(a.background, scope));
    if (/^data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/i.test(src)) {
      dom.classList.add("image-cover");
      dom.style.backgroundImage = 'url("' + src + '")';
    }
  }
  if (acts) wireActs(dom, a, scope);
  return dom;
}

const ACTS = ["go", "open", "back", "close", "run", "set", "new", "edit", "delete", "inspect"];
function wireActs(dom, a, scope) {
  if (!ACTS.some((k) => a[k])) return;
  dom.classList.add("act");
  if (!/^(BUTTON|A)$/.test(dom.tagName)) { dom.tabIndex = 0; dom.setAttribute("role", "button"); }
  const fire = async (ev) => {
    if (ev.target.closest(".act") !== dom) return; // inner block handles its own
    ev.stopPropagation();
    ev.preventDefault();
    await act(a, scope);
  };
  dom.addEventListener("click", fire);
  dom.addEventListener("keydown", (ev) => { if (ev.key === "Enter" && dom.tagName !== "BUTTON") fire(ev); });
}

const parseTarget = (t, scope) => {
  const [page, q = ""] = t.split("?");
  const params = {};
  q.split("&").filter(Boolean).forEach((kv) => { const i = kv.indexOf("="); params[kv.slice(0, i)] = interp(kv.slice(i + 1), scope, true); });
  return { page: page.trim(), params };
};
const parsePreset = (p, scope) => {
  const out = {};
  (p || "").split(",").filter((x) => x.includes("=")).forEach((kv) => { const i = kv.indexOf("="); out[kv.slice(0, i).trim()] = interp(kv.slice(i + 1).trim(), scope, true); });
  return out;
};
const entRef = (v, scope) => { const i = v.indexOf(":"); return [v.slice(0, i).trim(), +interp(v.slice(i + 1), scope, true)]; };

async function act(a, scope) {
  try {
    if (a.set) {
      a.set.split(";").forEach((kv) => { const i = kv.indexOf("="); S.state[kv.slice(0, i).trim().replace(/^state\./, "")] = interp(kv.slice(i + 1).trim(), scope, true); });
      return refresh();
    }
    if (a.close) return closeSheet();
    if (a.back) { if (S.sheet) return closeSheet(); return history.length > 1 ? history.back() : go(S.home); }
    if (a.go) { const t = parseTarget(a.go, scope); closeSheet(); return go(t.page, t.params); }
    if (a.open) { const t = parseTarget(a.open, scope); return openSheet(t.page, t.params); }
    if (a.inspect) { const [e, id] = entRef(a.inspect, scope); return inspect(entity(e), id); }
    if (a.new) return openForm(entity(a.new), null, parsePreset(a.preset, scope));
    if (a.edit) { const [e, id] = entRef(a.edit, scope); return openForm(entity(e), await api(`/api/records/${e}/${id}`)); }
    if (a.delete) {
      const [e, id] = entRef(a.delete, scope);
      if (!confirm("Delete this record?")) return;
      await api(`/api/records/${e}/${id}`, { method: "DELETE" });
      toast("Deleted");
      return changed();
    }
    if (a.run) {
      const action = S.m.action.find((x) => x.name === a.run);
      if ((a.confirm || action?.confirm) && !confirm(label(action) + "?")) return;
      const id = a.record ? +interp(a.record, scope, true) : undefined;
      const out = await api(`/api/actions/${a.run}`, { method: "POST", body: { id } });
      (out.messages?.length ? out.messages : ["Done"]).forEach((m) => toast(esc(m)));
      return changed();
    }
  } catch (err) { toast(esc(err.message), true); }
}

// ---------------------------------------------------------------- blocks
function children(node, scope, into) {
  for (const c of node.c || []) into.append(renderNode(c, scope));
  return into;
}

const box = (cls) => (node, scope) => children(node, scope, decorate(h("div", cls), node, scope));

const fieldVal = (f, r) => auto({ v: r[f.name], f, row: r });

const B = {
  stack: box("stack"),
  row: box("row"),
  card: box("card"),
  grid(node, scope) {
    const d = decorate(h("div", "grid"), node, scope);
    if (node.a.cols) d.style.setProperty("--cols", node.a.cols);
    else d.classList.add("auto-" + (node.a.min || "md"));
    return children(node, scope, d);
  },
  split(node, scope) {
    const d = decorate(h("div", `split side-${node.a.side || "left"} size-${node.a.size || "md"}`), node, scope);
    return children(node, scope, d);
  },
  section(node, scope) {
    const d = decorate(h("section", "section"), node, scope);
    if (node.a.title || node.a.subtitle) {
      const hd = h("header", "section-head");
      if (node.a.title) hd.append(h("h3", null, esc(interp(node.a.title, scope))));
      if (node.a.subtitle) hd.append(h("p", "muted", esc(interp(node.a.subtitle, scope))));
      d.append(hd);
    }
    return children(node, scope, d);
  },
  tabs(node, scope) {
    const tabs = (node.c || []).filter((c) => c.t === "tab");
    const key = (node.a.bind || "state.__tab").replace(/^state\./, "");
    const cur = S.state[key] || tabs[0]?.a.label;
    const d = decorate(h("div", "tabs"), node, scope);
    const strip = h("div", "seg");
    tabs.forEach((t) => {
      const b = h("button", t.a.label === cur ? "on" : "", (t.a.icon ? icon(t.a.icon) : "") + esc(interp(t.a.label, scope)));
      b.type = "button";
      b.onclick = () => { S.state[key] = t.a.label; refresh(); };
      strip.append(b);
    });
    d.append(strip);
    const active = tabs.find((t) => t.a.label === cur);
    if (active && active.c) d.append(children(active, scope, decorate(h("div", "tab-body stack enter en-fade"), active, scope)));
    return d;
  },
  tab: box("stack"),
  spacer: (node, scope) => decorate(h("div", "spacer"), node, scope),
  divider: (node, scope) => decorate(h("div", "divider", node.a.label ? `<span>${esc(interp(node.a.label, scope))}</span>` : ""), node, scope),
  slot: () => h("div", "slot"), // replaced during layout
  nav(node, scope) {
    return children(node, scope, decorate(h("nav", "nav nav-" + (node.a.variant || "list")), node, scope));
  },
  link(node, scope) {
    const a = decorate(h("a", "link"), node, scope);
    a.href = node.a.go ? "#/" + node.a.go.split("?")[0] : "#";
    if (node.a.go && parseTarget(node.a.go, scope).page === S.route.page) a.classList.add("on");
    if (node.a.icon) a.insertAdjacentHTML("beforeend", icon(node.a.icon));
    const lbl = h("span");
    if (node.a.label) lbl.textContent = interp(node.a.label, scope);
    children(node, scope, lbl);
    a.append(lbl);
    return a;
  },
  heading(node, scope) {
    const lvl = Math.min(4, Math.max(1, +(node.a.level || 2)));
    const d = decorate(h("h" + lvl, "heading" + (node.a.size ? " sz-" + node.a.size : "")), node, scope);
    return children(node, scope, d);
  },
  text(node, scope) {
    const a = node.a;
    const d = decorate(h("span", "text sz-" + (a.size || "md")), node, scope);
    if (a.weight) d.classList.add("w-" + a.weight);
    for (const k of ["muted", "mono", "italic"]) if (a[k] && a[k] !== "false") d.classList.add(k);
    if (a.clamp) { d.classList.add("clamp"); d.style.setProperty("--clamp", a.clamp); }
    return children(node, scope, d);
  },
  badge(node, scope) {
    const d = decorate(h("span", "badge"), node, scope);
    if (!node.a.tone) d.classList.add("tn-neutral");
    return children(node, scope, d);
  },
  icon: (node, scope) => decorate(h("span", "icon-wrap sz-" + (node.a.size || "md"), icon(node.a.name)), node, scope),
  image(node, scope) {
    const img = decorate(h("img", "image"), node, scope);
    img.src = interp(node.a.src, scope);
    img.alt = interp(node.a.alt || "", scope);
    img.loading = "lazy";
    if (node.a.fit) img.style.objectFit = node.a.fit;
    if (node.a.ratio) img.style.aspectRatio = node.a.ratio.replace(":", "/");
    return img;
  },
  avatar(node, scope) {
    const name = String(interp(node.a.name || "", scope) || "?");
    const d = decorate(h("span", "avatar sz-" + (node.a.size || "md")), node, scope);
    if (node.a.src) d.innerHTML = `<img src="${esc(interp(node.a.src, scope))}" alt="">`;
    else {
      d.textContent = name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join("").toUpperCase() || "?";
      let hsh = 0;
      for (const c of name) hsh = (hsh * 31 + c.charCodeAt(0)) % 360;
      d.style.setProperty("--hue", hsh);
    }
    return d;
  },
  stat(node, scope) {
    const a = node.a;
    const d = decorate(h("div", "stat"), node, scope);
    d.innerHTML = `<div class="stat-top">${a.icon ? icon(a.icon) : ""}<span>${esc(interp(a.label, scope))}</span></div><div class="stat-value num">…</div>${a.hint ? `<div class="muted sz-sm">${esc(interp(a.hint, scope))}</div>` : ""}`;
    const out = $(".stat-value", d);
    const show = (v, money) => {
      if (typeof v !== "number" || isNaN(v)) return (out.textContent = v ?? "—");
      countUp(out, v, money);
    };
    if (a.value != null) {
      const v = interp(a.value, scope, true);
      show(v !== "" && v != null && !isNaN(+v) ? +v : v, a.format === "money");
    } else {
      const ent = entity(a.from);
      const aggF = (a.agg || "count").split(":")[1];
      const money = a.format === "money" || fieldOf(ent, aggF)?.type === "money";
      query(node, scope, { agg: a.agg || "count" }).then((v) => show(v, money)).catch((e) => { out.textContent = "!"; out.title = e.message; });
    }
    return d;
  },
  progress(node, scope) {
    const v = +interp(node.a.value, scope, true) || 0, max = +interp(node.a.max ?? 100, scope, true) || 100;
    const pct = Math.max(0, Math.min(100, (v / max) * 100));
    const d = decorate(h("div", "progress"), node, scope);
    d.innerHTML = `${node.a.label ? `<div class="sz-sm muted">${esc(interp(node.a.label, scope))}</div>` : ""}<div class="bar"><i style="--to:${pct}%"></i></div>`;
    return d;
  },
  empty(node, scope) {
    const d = decorate(h("div", "empty"), node, scope);
    d.innerHTML = `${icon(node.a.icon || "sparkle")}<div>${esc(interp(node.a.text || "", scope))}</div>`;
    return children(node, scope, d);
  },
  fields(node, scope) {
    const rec = scope.vars[node.a.of], e = entity(scope.types[node.a.of]);
    const only = node.a.only?.split(",").map((s) => s.trim()), skip = node.a.skip?.split(",").map((s) => s.trim()) || [];
    const fs = e.field.filter((f) => (!only || only.includes(f.name)) && !skip.includes(f.name));
    const d = decorate(h("dl", "kv"), node, scope);
    d.innerHTML = fs.map((f) => { const v = fieldVal(f, rec); return `<dt>${esc(label(f))}</dt><dd>${v === "" ? '<span class="muted">—</span>' : esc(v)}</dd>`; }).join("");
    return d;
  },
  if(node, scope) {
    const d = h("div", "contents");
    if (evalTest(node.a.test, scope)) children(node, scope, d);
    return d;
  },
  each(node, scope) {
    const d = decorate(h("div", "contents"), node, scope);
    const alias = node.a.as || node.a.from;
    loading(d);
    query(node, scope).then((rows) => {
      d.replaceChildren();
      if (!rows.length) return d.append(emptyFor(node, scope));
      rows.forEach((r, i) => {
        const sc = node.a.group ? withVar(scope, alias, r, null) : withVar(scope, alias, r, node.a.from);
        for (const c of node.c || []) { const n = renderNode(c, sc); stagger(n, i); d.append(n); }
      });
    }).catch((e) => fail(d, e));
    return d;
  },
  record(node, scope) {
    const d = decorate(h("div", "contents"), node, scope);
    const id = +interp(node.a.id, scope, true);
    loading(d);
    (id ? api(`/api/records/${node.a.from}/${id}`) : Promise.reject(new Error("no id")))
      .then((r) => { d.replaceChildren(); children(node, withVar(scope, node.a.as || node.a.from, r, node.a.from), d); })
      .catch(() => { d.replaceChildren(h("div", "empty", icon("flag") + `<div>${esc(interp(node.a.empty || "Not found", scope))}</div>`)); });
    return d;
  },
  table(node, scope) {
    const a = node.a, e = entity(a.from), alias = a.as || a.from;
    const tkey = S.route.page + ":" + a.from + ":" + (a.where || "");
    const sort = S.sorts[tkey] ?? a.sort;
    const cols = (a.columns ? a.columns.split(",").map((c) => c.trim()) : e.field.map((f) => f.name)).map((c) => fieldOf(e, c) || { name: c, type: c === "created_at" ? "datetime" : "text" });
    const wrap = decorate(h("div", "table-wrap"), node, scope, { acts: false });
    loading(wrap);
    query(node, scope, { sort }).then((rows) => {
      wrap.replaceChildren();
      if (!rows.length) return wrap.append(emptyFor(node, scope));
      const t = h("table");
      const arrow = (c) => (sort === c ? " ↑" : sort === "-" + c ? " ↓" : "");
      t.innerHTML = `<thead><tr>${cols.map((c) => `<th data-c="${esc(c.name)}" class="${["money", "number", "integer"].includes(c.type) ? "r" : ""}">${esc(label(c))}${arrow(c.name)}</th>`).join("")}</tr></thead>`;
      const tb = h("tbody");
      rows.forEach((r, i) => {
        const tr = h("tr", "", cols.map((c) => `<td class="${["money", "number", "integer"].includes(c.type) ? "r num" : ""}">${esc(fieldVal(c, r))}</td>`).join(""));
        stagger(tr, i);
        wireActs(tr, a, withVar(scope, alias, r, a.from));
        tb.append(tr);
      });
      t.append(tb);
      $("thead", t).onclick = (ev) => { const c = ev.target.closest("th")?.dataset.c; if (!c) return; S.sorts[tkey] = sort === c ? "-" + c : c; refresh(); };
      wrap.append(t);
    }).catch((err) => fail(wrap, err));
    return wrap;
  },
  board(node, scope) {
    const a = node.a, e = entity(a.from), g = fieldOf(e, a.group), alias = a.as || a.from;
    const d = decorate(h("div", "board"), node, scope);
    loading(d);
    query({ ...node, a: { ...a, group: undefined } }, scope).then((rows) => {
      d.replaceChildren();
      let drag = null;
      g.options.forEach((opt) => {
        const items = rows.filter((r) => r[g.name] === opt);
        const col = h("div", "col");
        col.innerHTML = `<h4><span>${esc(opt)}</span><span class="count">${items.length}</span></h4>`;
        items.forEach((r, i) => {
          const sc = withVar(scope, alias, r, a.from);
          const item = h("div", "board-item");
          item.draggable = true;
          item.ondragstart = (ev) => { drag = r; item.classList.add("dragging"); ev.dataTransfer.effectAllowed = "move"; };
          item.ondragend = () => item.classList.remove("dragging");
          for (const c of node.c || []) item.append(renderNode(c, sc));
          if (!node.c) item.append(h("div", "card", esc(titleOf(e, r))));
          stagger(item, i);
          col.append(item);
        });
        col.ondragover = (ev) => { ev.preventDefault(); col.classList.add("over"); };
        col.ondragleave = () => col.classList.remove("over");
        col.ondrop = async (ev) => {
          ev.preventDefault();
          col.classList.remove("over");
          if (!drag || drag[g.name] === opt) return;
          try { await api(`/api/records/${a.from}/${drag.id}`, { method: "PUT", body: { [g.name]: opt } }); changed(); } catch (err) { toast(esc(err.message), true); }
        };
        d.append(col);
      });
    }).catch((err) => fail(d, err));
    return d;
  },
  calendar(node, scope) {
    const a = node.a, e = entity(a.from), df = fieldOf(e, a.date), alias = a.as || a.from;
    const ck = S.route.page + ":" + a.from;
    const now = new Date();
    const m = S.cal[ck] || new Date(now.getFullYear(), now.getMonth(), 1);
    const start = new Date(m);
    start.setDate(1 - ((m.getDay() + 6) % 7));
    const d = decorate(h("div", "calendar"), node, scope, { acts: false });
    const head = h("div", "cal-head");
    head.innerHTML = `<button type="button" data-n="-1" aria-label="Previous month">‹</button><strong>${m.toLocaleString(undefined, { month: "long", year: "numeric" })}</strong><button type="button" data-n="1" aria-label="Next month">›</button><button type="button" class="ghost" data-n="0">Today</button>`;
    head.onclick = (ev) => {
      const n = ev.target.closest("button")?.dataset.n;
      if (n === undefined) return;
      S.cal[ck] = n === "0" ? null : new Date(m.getFullYear(), m.getMonth() + +n, 1);
      refresh();
    };
    const grid = h("div", "cal");
    grid.innerHTML = Array.from({ length: 7 }, (_, i) => `<div class="dow">${new Date(2024, 0, 1 + i).toLocaleDateString(undefined, { weekday: "short" })}</div>`).join("");
    const cells = {};
    for (let i = 0; i < 42; i++) {
      const day = new Date(start); day.setDate(start.getDate() + i);
      const k = isoDay(day);
      const c = h("div", "day" + (day.getMonth() !== m.getMonth() ? " out" : "") + (k === todayIso() ? " today" : ""), `<div class="n">${day.getDate()}</div>`);
      c.ondblclick = () => openForm(e, null, { [a.date]: df.type === "datetime" ? k + "T10:00" : k });
      cells[k] = c;
      grid.append(c);
    }
    const first = isoDay(start), lastD = new Date(start); lastD.setDate(start.getDate() + 41);
    const ranged = { ...node, w: [...(node.w || []), { f: a.date, op: ">=", v: first }, { f: a.date, op: "<=", v: isoDay(lastD) + "T23:59" }] };
    query(ranged, scope, { sort: a.date }).then((rows) => {
      rows.forEach((r) => {
        const k = String(r[a.date] || "").slice(0, 10);
        if (!cells[k]) return;
        const sc = withVar(scope, alias, r, a.from);
        const ev = h("div", "ev");
        if (node.c) for (const c of node.c) ev.append(renderNode(c, sc));
        else ev.textContent = (a.title ? interp(a.title, sc) : (df.type === "datetime" ? String(r[a.date]).slice(11, 16) + " " : "") + titleOf(e, r));
        wireActs(ev, a, sc);
        cells[k].append(ev);
      });
    }).catch((err) => toast(esc(err.message), true));
    d.append(head, grid);
    return d;
  },
  chart(node, scope) {
    const a = node.a, kind = a.kind || "bar", H = +(a.height || 180);
    const d = decorate(h("div", "chart"), node, scope);
    if (a.label) d.append(h("div", "sz-sm muted", esc(interp(a.label, scope))));
    const ent = entity(a.from), money = fieldOf(ent, (a.agg || "").split(":")[1])?.type === "money";
    const fmt = (v) => (money ? moneyFmt.format(v) : (+v).toLocaleString());
    const area = h("div", "chart-area");
    area.style.height = H + "px";
    d.append(area);
    query(node, scope).then((all) => {
      let groups = all;
      if (!groups.length || groups.every((g) => !g.value)) return area.replaceWith(h("div", "empty sm", icon("chart") + "<div>No data yet</div>"));
      const max = Math.max(...groups.map((g) => +g.value || 0), 1);
      const lbl = (g) => (/^\d{4}-\d\d(-\d\d)?$/.test(g.label) ? (g.label.length === 7 ? new Date(g.label + "-01T00:00").toLocaleDateString(undefined, { month: "short", year: "2-digit" }) : fmtDate(g.label)) : g.label);
      if (kind === "donut") {
        groups = groups.filter((g) => +g.value);
        const total = groups.reduce((s, g) => s + (+g.value || 0), 0) || 1;
        let acc = 0;
        const R = 15.9155, segs = groups.map((g, i) => {
          const pct = ((+g.value || 0) / total) * 100;
          const s = `<circle r="${R}" cx="21" cy="21" fill="none" stroke="var(--c${i % 6})" stroke-width="6" stroke-dasharray="${pct} ${100 - pct}" stroke-dashoffset="${25 - acc}"><title>${esc(g.label)}: ${esc(fmt(g.value))}</title></circle>`;
          acc += pct; return s;
        }).join("");
        area.innerHTML = `<div class="donut"><svg viewBox="0 0 42 42" class="grow-in">${segs}</svg><ul>${groups.map((g, i) => `<li><i style="background:var(--c${i % 6})"></i>${esc(lbl(g))}<b class="num">${esc(fmt(g.value))}</b></li>`).join("")}</ul></div>`;
      } else if (kind === "line") {
        const W = 100, n = groups.length, xs = (i) => (n === 1 ? W / 2 : (i / (n - 1)) * W), ys = (v) => 95 - ((+v || 0) / max) * 85;
        const pts = groups.map((g, i) => `${xs(i)},${ys(g.value)}`).join(" ");
        area.innerHTML = `<svg viewBox="0 0 100 100" preserveAspectRatio="none" class="line"><polyline points="0,100 ${pts} 100,100" class="fill"/><polyline points="${pts}" class="stroke" vector-effect="non-scaling-stroke"/></svg><div class="axis">${groups.length > 1 ? `<span>${esc(lbl(groups[0]))}</span><span>${esc(lbl(groups[groups.length - 1]))}</span>` : `<span>${esc(lbl(groups[0]))}</span>`}</div><div class="chart-max num">${esc(fmt(max))}</div>`;
      } else {
        area.innerHTML = `<div class="bars">${groups.map((g, i) => `<div class="b" title="${esc(g.label)}: ${esc(fmt(g.value))}"><span class="v num">${esc(fmt(g.value))}</span><i style="--to:${((+g.value || 0) / max) * 100}%;animation-delay:${i * 40}ms"></i><span class="l">${esc(lbl(g))}</span></div>`).join("")}</div>`;
      }
    }).catch((err) => fail(area, err));
    return d;
  },
  form(node, scope) {
    const a = node.a, e = entity(a.entity);
    const d = decorate(h("form", "form stack"), node, scope, { acts: false });
    const id = a.id ? +interp(a.id, scope, true) : null;
    const fieldsWanted = [];
    const walk = (n) => (n.c || []).forEach((c) => { if (c.t === "field") fieldsWanted.push(c); else if (typeof c === "object") walk(c); });
    walk(node);
    const specs = fieldsWanted.length ? fieldsWanted.map((c) => ({ f: fieldOf(e, c.a.name), lbl: c.a.label, ph: c.a.placeholder })) : e.field.map((f) => ({ f }));
    loading(d);
    (id ? api(`/api/records/${e.name}/${id}`) : Promise.resolve(null)).then(async (rec) => {
      const preset = parsePreset(a.preset, scope);
      const inner = await formFields(e, specs, rec || preset, !rec);
      d.replaceChildren(inner, h("div", "err"));
      const row = h("div", "row jc-end");
      const btn = h("button", "btn v-primary", esc(interp(a.submit || (rec ? "Save" : "Add"), scope)));
      row.append(btn);
      d.append(row);
      d.onsubmit = async (ev) => {
        ev.preventDefault();
        const data = { ...(rec ? {} : preset), ...readForm(d, e, specs.map((s) => s.f)) };
        try {
          await (rec ? api(`/api/records/${e.name}/${rec.id}`, { method: "PUT", body: data }) : api(`/api/records/${e.name}`, { method: "POST", body: data }));
          toast("Saved");
          const then = a.then || (rec ? "stay" : "reset");
          if (then === "back") return act({ back: true }, scope);
          if (then === "close") return closeSheet();
          if (then.startsWith("go:")) return act({ go: then.slice(3) }, scope);
          changed();
        } catch (err) { $(".err", d).textContent = err.message; }
      };
    }).catch((err) => fail(d, err));
    return d;
  },
  field: () => h("span", "contents"), // drawn by <form>
  input(node, scope) {
    const a = node.a, key = a.bind.replace(/^state\./, "");
    const wrap = decorate(h("label", "input-wrap"), node, scope);
    if (a.label) wrap.append(h("span", "sz-sm muted", esc(interp(a.label, scope))));
    const i = h("input");
    i.type = a.type || "text";
    i.placeholder = interp(a.placeholder || "", scope);
    i.value = S.state[key] ?? "";
    i.dataset.bind = key;
    i.oninput = debounce(() => { S.state[key] = i.value; refresh(); }, 250);
    wrap.append(i);
    return wrap;
  },
  search(node, scope) {
    const key = node.a.bind.replace(/^state\./, "");
    const wrap = decorate(h("label", "search-wrap"), node, scope);
    wrap.innerHTML = icon("search");
    const i = h("input");
    i.type = "search";
    i.placeholder = interp(node.a.placeholder || "Search", scope);
    i.value = S.state[key] ?? "";
    i.dataset.bind = key;
    i.oninput = debounce(() => { S.state[key] = i.value; refresh(); }, 250);
    wrap.append(i);
    return wrap;
  },
  select(node, scope) {
    const a = node.a, key = a.bind.replace(/^state\./, "");
    let opts = a.options.split(",").map((s) => s.trim());
    if (opts.length === 1 && opts[0].includes(".")) { const [en, fn] = opts[0].split("."); opts = fieldOf(entity(en), fn)?.options || []; }
    const wrap = decorate(h("label", "input-wrap"), node, scope);
    if (a.label) wrap.append(h("span", "sz-sm muted", esc(interp(a.label, scope))));
    const s = h("select");
    s.dataset.bind = key;
    s.innerHTML = `<option value="">${esc(interp(a.placeholder || "All", scope))}</option>` + opts.map((o) => `<option ${S.state[key] === o ? "selected" : ""}>${esc(o)}</option>`).join("");
    s.onchange = () => { S.state[key] = s.value; refresh(); };
    wrap.append(s);
    return wrap;
  },
  button(node, scope) {
    const a = node.a;
    const b = decorate(h("button", "btn v-" + (a.variant || "soft") + (a.size ? " sz-" + a.size : "")), node, scope);
    b.type = "button";
    if (a.icon) b.insertAdjacentHTML("beforeend", icon(a.icon));
    if (a.label) b.append(document.createTextNode(interp(a.label, scope)));
    children(node, scope, b);
    if (!b.textContent.trim() && a.icon) b.classList.add("icon-only");
    return b;
  },
};

function renderNode(n, scope) {
  if (typeof n === "string") return document.createTextNode(interp(n, scope) ?? "");
  const f = B[n.t];
  if (!f) return h("span", "muted", `[${esc(n.t)}]`);
  try { return f(n, scope); } catch (err) { console.error(n, err); return h("span", "bad", `⚠ ${esc(n.t)}: ${esc(err.message)}`); }
}
const renderNodes = (nodes, scope) => { const f = document.createDocumentFragment(); (nodes || []).forEach((n) => f.append(renderNode(n, scope))); return f; };

const stagger = (el, i) => { if (el.nodeType === 1) { el.classList.add("enter", "en-item"); el.style.animationDelay = Math.min(i, 14) * 35 + "ms"; } };
const loading = (el) => el.replaceChildren(h("div", "skeleton"));
const fail = (el, err) => el.replaceChildren(h("div", "empty sm bad", icon("flag") + `<div>${esc(err.message)}</div>`));
const emptyFor = (node, scope) => h("div", "empty sm", icon("sparkle") + `<div>${esc(interp(node.a.empty || "Nothing here yet", scope))}</div>`);
const debounce = (fn, ms) => { let t; return (...x) => { clearTimeout(t); t = setTimeout(() => fn(...x), ms); }; };

function countUp(node, to, money) {
  const show = (x) => (node.textContent = money ? moneyFmt.format(x) : Number.isInteger(to) ? Math.round(x).toLocaleString() : (+x.toFixed(2)).toLocaleString());
  if (document.documentElement.classList.contains("motion-none") || node.dataset.done) return show(to);
  const t0 = performance.now(), dur = 650;
  const step = (t) => { const p = Math.min(1, (t - t0) / dur); show(to * (1 - Math.pow(1 - p, 3))); if (p < 1) requestAnimationFrame(step); };
  requestAnimationFrame(step);
}

// ---------------------------------------------------------------- pages, routing
function pageTree(name, withLayout = true) {
  const p = S.pages[name];
  if (!p) return null;
  if (!withLayout || !p.layout || !S.pages[p.layout]) return p.tree;
  const fill = (nodes) => nodes.flatMap((n) => (typeof n === "object" && n.t === "slot" ? p.tree : typeof n === "object" && n.c ? [{ ...n, c: fill(n.c) }] : [n]));
  return fill(S.pages[p.layout].tree);
}

function readRoute() {
  const raw = decodeURIComponent(location.hash.replace(/^#\/?/, ""));
  const [page, q = ""] = raw.split("?");
  return { page: page || S.home, params: Object.fromEntries(new URLSearchParams(q)) };
}

function go(page, params = {}) {
  const q = new URLSearchParams(Object.entries(params).filter(([, v]) => v !== undefined && v !== null && v !== "")).toString();
  const target = "#/" + page + (q ? "?" + q : "");
  if (location.hash === target) return refresh();
  location.hash = target; // hashchange renders
}

async function render(keepState = false) {
  const r = readRoute();
  if (!keepState || r.page !== S.route.page || JSON.stringify(r.params) !== JSON.stringify(S.route.params)) { S.state = {}; S.sorts = {}; }
  S.route = r;
  const tree = pageTree(r.page);
  const root = $("#app");
  pass = new Map();
  S.ctxParams = r.params;
  if (!tree) { root.replaceChildren(h("div", "empty", icon("flag") + `<div>No page “${esc(r.page)}”. <a href="#/${esc(S.home)}">Go home</a></div>`)); return; }
  const p = S.pages[r.page];
  document.title = (p.title ? p.title + " · " : "") + S.m.app.name;
  // keep focus and caret in bound inputs across re-renders
  const ae = document.activeElement, bind = ae?.dataset?.bind, caret = ae?.selectionStart;
  const frag = renderNodes(tree, rootScope());
  root.replaceChildren(frag);
  if (bind) { const el = root.querySelector(`[data-bind="${CSS.escape(bind)}"]`); if (el) { el.focus(); try { el.setSelectionRange(caret, caret); } catch {} } }
  if (S.sheet) renderSheet();
}

const refresh = debounce(() => render(true), 30);
// Data changed: redraw the page and any open sheet.
function changed() { closeLayer("#modal"); refresh(); }

window.addEventListener("hashchange", () => render(false));

// ---------------------------------------------------------------- layers: sheet, modal
function openLayer(sel) {
  const l = $(sel);
  l.setAttribute("aria-hidden", "false");
  l.onclick = (ev) => { if (ev.target === l) sel === "#sheet" ? closeSheet() : closeLayer(sel); };
}
const closeLayer = (sel) => $(sel).setAttribute("aria-hidden", "true");

function openSheet(page, params) { S.sheet = { page, params }; renderSheet(); openLayer("#sheet"); }
function closeSheet() { if (!S.sheet) return; S.sheet = null; closeLayer("#sheet"); }
function renderSheet() {
  const { page, params } = S.sheet;
  const keep = S.ctxParams;
  S.ctxParams = params;
  const body = $("#sheet .sheet-body");
  body.replaceChildren(renderNodes(pageTree(page, false) || [], rootScope()));
  const x = h("button", "ghost icon-only sheet-x", "✕");
  x.onclick = closeSheet;
  body.prepend(x);
  S.ctxParams = keep;
}

// Premade record sheet: every field, the entity's actions, edit, delete.
async function inspect(e, id) {
  let r;
  try { r = await api(`/api/records/${e.name}/${id}`); } catch (err) { return toast(esc(err.message), true); }
  const actions = S.m.action.filter((a) => a.entity === e.name);
  const body = $("#sheet .sheet-body");
  S.sheet = null;
  body.innerHTML = `<button class="ghost icon-only sheet-x">✕</button>
    <div class="stack g-md enter en-rise"><div class="muted sz-sm">${esc(label(e))} #${r.id}</div><h2 class="heading">${esc(titleOf(e, r))}</h2>
    <dl class="kv">${e.field.map((f) => { const v = fieldVal(f, r); return `<dt>${esc(label(f))}</dt><dd>${v === "" ? '<span class="muted">—</span>' : esc(v)}</dd>`; }).join("")}</dl>
    <div class="row g-sm wrap">${actions.map((a) => `<button class="btn v-primary" data-a="${esc(a.name)}">${esc(label(a))}</button>`).join("")}</div>
    <div class="row g-sm"><button class="btn v-soft" data-edit>${icon("edit")}Edit</button><button class="btn v-danger" data-del>${icon("trash")}Delete</button></div></div>`;
  openLayer("#sheet");
  const done = () => { closeLayer("#sheet"); changed(); };
  $(".sheet-x", body).onclick = () => closeLayer("#sheet");
  $("[data-edit]", body).onclick = () => { closeLayer("#sheet"); openForm(e, r); };
  $("[data-del]", body).onclick = async () => {
    if (!confirm("Delete this record?")) return;
    try { await api(`/api/records/${e.name}/${id}`, { method: "DELETE" }); toast("Deleted"); done(); } catch (err) { toast(esc(err.message), true); }
  };
  body.querySelectorAll("[data-a]").forEach((b) => (b.onclick = async () => {
    const a = actions.find((x) => x.name === b.dataset.a);
    if (a.confirm && !confirm(label(a) + "?")) return;
    try {
      const out = await api(`/api/actions/${a.name}`, { method: "POST", body: { id } });
      (out.messages?.length ? out.messages : ["Done"]).forEach((m) => toast(esc(m)));
      refresh(); inspect(e, id);
    } catch (err) { toast(esc(err.message), true); }
  }));
}

// ---------------------------------------------------------------- forms
async function formFields(e, specs, values, isNew) {
  const refOpts = {};
  for (const { f } of specs) if (f && f.type === "ref" && !refOpts[f.name]) {
    const t = entity(f.to);
    refOpts[f.name] = (await api("/api/data", { method: "POST", body: { from: f.to, limit: 1000, sort: displayField(t) } })).map((x) => [x.id, titleOf(t, x)]);
  }
  const wrap = h("div", "stack g-sm");
  for (const { f, lbl, ph } of specs) {
    if (!f) continue;
    let v = values?.[f.name];
    if ((v === undefined || v === null) && isNew) v = f.default ?? "";
    v ??= "";
    const n = `name="${esc(f.name)}"`, req = f.required ? "required" : "", p = ph ? `placeholder="${esc(ph)}"` : "";
    let input;
    switch (f.type) {
      case "longtext": input = `<textarea ${n} rows="3" ${req} ${p}>${esc(v)}</textarea>`; break;
      case "bool": input = `<input type="checkbox" ${n} ${v === true || v === "true" ? "checked" : ""}>`; break;
      case "enum": input = `<select ${n} ${req}><option value=""></option>${f.options.map((o) => `<option ${o === v ? "selected" : ""}>${esc(o)}</option>`).join("")}</select>`; break;
      case "ref": input = `<select ${n} ${req}><option value=""></option>${refOpts[f.name].map(([id, t]) => `<option value="${id}" ${String(id) === String(v) ? "selected" : ""}>${esc(t)}</option>`).join("")}</select>`; break;
      case "money": case "number": input = `<input type="number" step="any" ${n} value="${esc(v)}" ${req} ${p}>`; break;
      case "integer": input = `<input type="number" step="1" ${n} value="${esc(v)}" ${req} ${p}>`; break;
      case "date": input = `<input type="date" ${n} value="${esc(String(v).slice(0, 10))}" ${req}>`; break;
      case "datetime": input = `<input type="datetime-local" ${n} value="${esc(String(v).slice(0, 16))}" ${req}>`; break;
      case "email": input = `<input type="email" ${n} value="${esc(v)}" ${req} ${p}>`; break;
      case "phone": input = `<input type="tel" ${n} value="${esc(v)}" ${req} ${p}>`; break;
      default: input = `<input ${n} value="${esc(v)}" ${req} ${p}>`;
    }
    wrap.append(h("label", "form-field", `<span>${esc(lbl || label(f))}${f.required ? " *" : ""}</span>${input}`));
  }
  return wrap;
}

function readForm(form, e, fields) {
  const data = {};
  for (const f of fields) {
    if (!f) continue;
    const inp = form.elements[f.name];
    if (!inp) continue;
    data[f.name] = f.type === "bool" ? inp.checked : f.type === "ref" ? (inp.value ? +inp.value : null) : inp.value === "" ? null : inp.value;
  }
  return data;
}

// Premade create/edit form in a modal.
async function openForm(e, rec, preset = {}) {
  const card = $("#modal .modal-card");
  const specs = e.field.map((f) => ({ f }));
  card.replaceChildren(h("h2", "heading", `${rec ? "Edit" : "New"} ${esc(label(e).replace(/s$/, "").toLowerCase())}`));
  const form = h("form", "stack g-md");
  form.append(await formFields(e, specs, rec || preset, !rec), h("div", "err"));
  const row = h("div", "row jc-end g-sm", `<button type="button" class="btn v-ghost" data-cancel>Cancel</button><button class="btn v-primary">Save</button>`);
  form.append(row);
  card.append(form);
  openLayer("#modal");
  form.querySelector("input,select,textarea")?.focus();
  $("[data-cancel]", form).onclick = () => closeLayer("#modal");
  form.onsubmit = async (ev) => {
    ev.preventDefault();
    const data = { ...(rec ? {} : preset), ...readForm(form, e, e.field) };
    try {
      await (rec ? api(`/api/records/${e.name}/${rec.id}`, { method: "PUT", body: data }) : api(`/api/records/${e.name}`, { method: "POST", body: data }));
      toast("Saved");
      changed();
    } catch (err) { $(".err", form).textContent = err.message; }
  };
}

document.addEventListener("keydown", (ev) => {
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "k") { ev.preventDefault(); toggleCmd(); return; }
  if (ev.key === "Escape") {
    if ($("#cmd").getAttribute("aria-hidden") === "false") return closeLayer("#cmd");
    if ($("#modal").getAttribute("aria-hidden") === "false") return closeLayer("#modal");
    closeSheet(); closeLayer("#sheet");
  }
});

// ---------------------------------------------------------------- theme
function applyTheme() {
  const t = S.m.app.theme || {};
  const root = document.documentElement;
  root.style.setProperty("--accent", t.accent || "#6366f1");
  const dark = t.mode === "dark" || (t.mode !== "light" && matchMedia("(prefers-color-scheme: dark)").matches);
  root.classList.toggle("dark", dark);
  root.className = root.className.replace(/\b(motion|radius|density|font)-\S+/g, "").trim();
  root.classList.add("motion-" + (t.motion || "subtle"), "radius-" + (t.radius || "soft"), "density-" + (t.density || "comfy"), "font-" + (t.font || "system"));
  $("#helper-btn").hidden = t.helper === "hidden";
}

// ---------------------------------------------------------------- AI helper (command bar)
const log = $("#cmd-log");
function say(html, who = "bot") { const d = h("div", "msg " + who, html); log.append(d); log.scrollTop = log.scrollHeight; return d; }
const PLACEHOLDER = { ask: "Who hasn't paid yet?", change: "Make the home page show today's bookings as a timeline", history: "" };

async function toggleCmd(force) {
  if (S.packaged) return;
  const c = $("#cmd");
  const open = force ?? c.getAttribute("aria-hidden") !== "false";
  if (!open) return closeLayer("#cmd");
  openLayer("#cmd");
  const st = await api("/api/agent/status").catch(() => ({}));
  $("#cmd-model").textContent = st.configured ? st.model : "No AI key set: put one in .kur/config.toml";
  if (!S.m) setMode("change");
  $("#cmd-input").focus();
}
$("#helper-btn").onclick = () => toggleCmd(true);

function setMode(m) {
  S.mode = m;
  $("#cmd-mode").querySelectorAll("button").forEach((b) => b.classList.toggle("on", b.dataset.mode === m));
  $("#cmd-input").placeholder = PLACEHOLDER[m];
  $("#cmd-input").disabled = m === "history";
  if (m === "history") showHistory();
}
$("#cmd-mode").onclick = (ev) => { const b = ev.target.closest("button"); if (b) setMode(b.dataset.mode); };
$("#cmd-input").onkeydown = (ev) => {
  if (ev.key === "Tab") { ev.preventDefault(); const order = ["ask", "change", "history"]; setMode(order[(order.indexOf(S.mode) + 1) % 3]); }
};

async function showHistory() {
  const snaps = (await api("/api/snapshots").catch(() => [])).reverse();
  const d = say(`<b>History</b><div class="muted sz-sm">A snapshot is saved before every app change. Restoring also saves the current state first, so you can always undo.</div>`);
  if (!snaps.length) return d.insertAdjacentHTML("beforeend", '<div class="muted">No snapshots yet.</div>');
  snaps.slice(0, 12).forEach((s) => {
    const r = h("div", "row al-center", `<span class="num">${esc(s.id.replace(/^(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d).*/, "$1-$2-$3 $4:$5:$6"))}</span><span class="spacer"></span><button class="btn v-soft sz-sm">Restore</button>`);
    $("button", r).onclick = async () => {
      if (!confirm("Restore this snapshot? Current state is saved first.")) return;
      try { await api("/api/rollback", { method: "POST", body: { id: s.id } }); toast("Restored"); closeLayer("#cmd"); boot(); } catch (err) { toast(esc(err.message), true); }
    };
    d.append(r);
  });
}

$("#cmd-form").onsubmit = async (ev) => {
  ev.preventDefault();
  const text = $("#cmd-input").value.trim();
  if (!text || S.mode === "history") return;
  $("#cmd-input").value = "";
  say(esc(text), "me");
  const wait = say('<span class="thinking">Thinking</span>');
  try {
    if (!S.m) return await propose(wait, "/api/agent/build", text);
    if (S.mode === "ask") {
      const a = await api("/api/agent/ask", { method: "POST", body: { question: text } });
      wait.innerHTML = `${esc(a.text)}<details><summary>How I checked</summary><pre>${esc(a.code)}</pre><pre>${esc(JSON.stringify(a.data, null, 2))}</pre></details>`;
    } else await propose(wait, "/api/agent/propose", text);
  } catch (err) { wait.innerHTML = `<span class="bad">${esc(err.message)}</span>`; }
  log.scrollTop = log.scrollHeight;
};

async function propose(wait, url, text) {
  wait.innerHTML = '<span class="thinking">Designing</span>';
  const r = await api(url, { method: "POST", body: { request: text } });
  const p = r.proposal;
  const notes = r.migration.notes.map((n) => `<li>${esc(n)}</li>`).join("");
  wait.innerHTML = `${p.plan ? `<div class="muted pre">${esc(p.plan)}</div>` : ""}
    <b>Proposed changes</b><ul>${p.diff.summary.map((s) => `<li>${esc(s)}</li>`).join("") || "<li>No changes</li>"}</ul>
    ${notes ? `<b>Data notes</b><ul>${notes}</ul>` : ""}
    <details><summary>What the AI wrote${p.attempts > 1 ? ` (fixed itself ${p.attempts - 1}×)` : ""}</summary><pre>${esc(p.patch)}</pre></details>
    <div class="row g-sm"><button class="btn v-primary" data-ok>Apply</button><button class="btn v-ghost" data-no>Discard</button></div>`;
  const row = wait.querySelector(".row");
  if (!p.diff.summary.length) { row.innerHTML = "<span>Nothing to change.</span>"; return; }
  $("[data-ok]", wait).onclick = async () => {
    try {
      await api("/api/agent/apply", { method: "POST", body: { id: r.id } });
      row.innerHTML = "<span>✓ Applied. Undo any time from History.</span>";
      await boot();
    } catch (err) { toast(esc(err.message), true); }
  };
  $("[data-no]", wait).onclick = () => (row.innerHTML = "<span>Discarded.</span>");
}

// ---------------------------------------------------------------- first run
async function onboarding() {
  const list = (await api("/api/templates").catch(() => [])).filter((t) => !t.part);
  const st = await api("/api/agent/status").catch(() => ({}));
  document.title = "Kur";
  $("#helper-btn").hidden = true;
  const root = $("#app");
  root.innerHTML = `<div class="onboard stack g-xl al-center enter en-rise">
    <div class="stack g-sm al-center"><div class="spark">✦</div><h1 class="heading sz-3xl">Describe the app you need</h1>
    <p class="muted">The AI designs it for your business: data, logic and every screen.</p></div>
    <form id="ob-form" class="stack g-sm w-md" style="width:100%">
      <textarea id="ob-needs" rows="4" placeholder="I run a tour agency in Osh. We sell tours to Issyk-Kul, take deposits, and need to see who still owes money."></textarea>
      <div class="row al-center"><span class="muted sz-sm">${st.configured ? "Uses " + esc(st.model) : "No AI key yet: put one in .kur/config.toml"}</span><span class="spacer"></span><button class="btn v-primary" ${st.configured ? "" : "disabled"}>Design it</button></div>
    </form>
    <div id="ob-out" class="w-md" style="width:100%"></div>
    <div class="stack g-sm al-center"><span class="muted sz-sm">or start from a shared config</span>
    <div class="row g-sm wrap jc-center">${list.map((t, i) => `<button class="chip enter en-pop" style="animation-delay:${i * 60}ms;--chip:${esc(t.accent)}" data-t="${esc(t.id)}" title="${esc(t.description)}">${esc(t.name)}</button>`).join("")}</div></div>
  </div>`;
  root.querySelectorAll("[data-t]").forEach((b) => (b.onclick = async () => {
    try { await api("/api/init", { method: "POST", body: { id: b.dataset.t } }); boot(); } catch (e) { toast(esc(e.message), true); }
  }));
  $("#ob-form").onsubmit = async (ev) => {
    ev.preventDefault();
    const needs = $("#ob-needs").value.trim();
    if (!needs) return;
    const out = $("#ob-out");
    out.innerHTML = "";
    const wait = h("div", "msg bot");
    out.append(wait);
    try { await propose(wait, "/api/agent/build", needs); } catch (e) { wait.innerHTML = `<span class="bad">${esc(e.message)}</span>`; }
  };
}

// ---------------------------------------------------------------- boot
async function boot() {
  try {
    const info = await api("/api/app");
    S.packaged = !!info.packaged;
    S.m = normalize(info.manifest);
    S.pages = info.pages;
    S.home = info.home;
    try { moneyFmt = new Intl.NumberFormat(undefined, { style: "currency", currency: S.m.app.currency || "USD" }); } catch {}
    applyTheme();
    if (info.out_of_sync) {
      const t = toast(`app.toml was edited. <button class="btn v-primary sz-sm">Apply</button>`, false, 0);
      $("button", t).onclick = async () => { try { await api("/api/sync", { method: "POST" }); t.remove(); toast("Applied"); boot(); } catch (e) { toast(esc(e.message), true); } };
    }
    if (!location.hash || !S.pages[readRoute().page]) history.replaceState(null, "", "#/" + S.home);
    render(false);
  } catch (e) {
    if (/no app yet/.test(e.message)) return onboarding();
    $("#app").innerHTML = `<div class="empty">${esc(e.message)}</div>`;
  }
}

boot();
