//! The app manifest: one TOML file that fully describes an app.
//! Entities (data), pages (AI-designed UI markup), actions and hooks (logic), theme.
//! This is the "dotfile" people share.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub app: AppMeta,
    #[serde(default, rename = "entity", skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<Entity>,
    /// Screens. Each page's `ui` is markup composed from Kur's building blocks.
    #[serde(default, rename = "page", skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    /// Legacy (v0.1) fixed screens. Converted to pages by [`Manifest::upgraded`].
    #[serde(default, rename = "view", skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<View>,
    #[serde(default, rename = "action", skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    #[serde(default, rename = "hook", skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<Hook>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppMeta {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// ISO 4217 code used to display money fields.
    #[serde(default = "default_currency")]
    pub currency: String,
    /// Page shown first. Default: the first page that isn't used as a layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    #[serde(default)]
    pub theme: Theme,
}

fn default_currency() -> String {
    "USD".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Theme {
    #[serde(default = "default_accent")]
    pub accent: String,
    /// "dark" | "light" | "auto"
    #[serde(default = "default_mode")]
    pub mode: String,
    /// "none" | "subtle" | "lively"
    #[serde(default = "default_motion")]
    pub motion: String,
    /// "sharp" | "soft" | "round"
    #[serde(default = "default_radius")]
    pub radius: String,
    /// "compact" | "comfy" | "airy"
    #[serde(default = "default_density")]
    pub density: String,
    /// "system" | "rounded" | "serif" | "mono"
    #[serde(default = "default_font")]
    pub font: String,
    /// Where the AI helper button sits: "corner" | "hidden" (Ctrl+K always works).
    #[serde(default = "default_helper")]
    pub helper: String,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: default_accent(),
            mode: default_mode(),
            motion: default_motion(),
            radius: default_radius(),
            density: default_density(),
            font: default_font(),
            helper: default_helper(),
        }
    }
}
fn default_radius() -> String {
    "soft".into()
}
fn default_density() -> String {
    "comfy".into()
}
fn default_font() -> String {
    "system".into()
}
fn default_helper() -> String {
    "corner".into()
}
fn default_accent() -> String {
    "#6366f1".into()
}
fn default_mode() -> String {
    "auto".into()
}
fn default_motion() -> String {
    "subtle".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entity {
    /// snake_case identifier, e.g. "client"
    pub name: String,
    /// Human label, e.g. "Clients"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Field shown when this record is referenced elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(default, rename = "field", skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Field {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// For enum fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// For ref fields: target entity name.
    #[serde(default, rename = "to", skip_serializing_if = "Option::is_none")]
    pub ref_to: Option<String>,
    /// Default value (as TOML value).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<toml::Value>,
    /// Previous name; lets a migration rename the column instead of orphaning data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed_from: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    Longtext,
    Number,
    Integer,
    /// Stored as integer minor units (cents). Never floats.
    Money,
    Bool,
    Date,
    Datetime,
    Enum,
    Ref,
    Email,
    Phone,
    Url,
}

impl FieldType {
    pub fn sql_type(self) -> &'static str {
        match self {
            FieldType::Number => "REAL",
            FieldType::Integer | FieldType::Money | FieldType::Bool | FieldType::Ref => "INTEGER",
            _ => "TEXT",
        }
    }
}

/// A screen. Its look is entirely the `ui` markup (see docs/SPEC.md):
/// no premade layout, only premade building blocks.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Page {
    /// snake_case; also the route: `#/name?param=value`
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// URL parameters this page accepts, e.g. ["id"]. Available as `{params.id}`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    /// Another page to wrap this one in; that page marks where with `<slot/>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    pub ui: String,
}

/// Legacy v0.1 screen.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct View {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub kind: ViewKind,
    /// Required for every kind except dashboard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    /// table: visible columns (default: all fields)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// kanban: enum field to group by
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    /// calendar: date/datetime field
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_field: Option<String>,
    /// Optional fixed filter: field -> value
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub filter: toml::Table,
    /// Default sort: "field" or "-field"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    /// dashboard: stat cards
    #[serde(default, rename = "stat", skip_serializing_if = "Vec::is_empty")]
    pub stats: Vec<Stat>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Table,
    Kanban,
    Calendar,
    Dashboard,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stat {
    pub label: String,
    pub entity: String,
    /// "count" | "sum" | "avg"
    #[serde(default = "default_agg")]
    pub agg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub filter: toml::Table,
}
fn default_agg() -> String {
    "count".into()
}

/// A button the user presses on a record (or on the whole entity).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Action {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    pub entity: String,
    /// Rhai source. `record` is the current record (map) when run on a record.
    pub code: String,
    /// Entities this script may read. The action's own entity is always readable.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<String>,
    /// Entities this script may write.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm: bool,
}

/// Logic that runs automatically.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hook {
    /// Optional id, so patches can replace or remove this hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub entity: String,
    /// "before_save" (may modify `record`, or throw to reject) | "after_save"
    pub on: HookEvent,
    pub code: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HookEvent {
    BeforeSave,
    AfterSave,
}

impl Manifest {
    pub fn from_toml(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    pub fn entity(&self, name: &str) -> Option<&Entity> {
        self.entities.iter().find(|e| e.name == name)
    }

    pub fn page(&self, name: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.name == name)
    }

    pub fn view(&self, name: &str) -> Option<&View> {
        self.views.iter().find(|v| v.name == name)
    }

    pub fn action(&self, name: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.name == name)
    }
}

impl Entity {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    pub fn table_name(&self) -> String {
        table_name(&self.name)
    }

    pub fn display_field(&self) -> Option<&str> {
        self.display
            .as_deref()
            .or_else(|| self.fields.iter().find(|f| f.kind == FieldType::Text).map(|f| f.name.as_str()))
    }
}

pub fn table_name(entity: &str) -> String {
    format!("e_{entity}")
}

pub const RESERVED_FIELDS: &[&str] = &["id", "created_at", "updated_at"];
