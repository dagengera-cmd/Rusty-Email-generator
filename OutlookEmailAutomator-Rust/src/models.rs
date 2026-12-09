use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct CellStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub br: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bb: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bl: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fs: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub va: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderCell {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rs: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cs: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<CellStyle>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rs: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cs: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub covered: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteEntry {
    pub label: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoutingEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseExcelResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancelled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_used: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_names: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_sheet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_order: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_data: Option<BTreeMap<String, Vec<BTreeMap<String, Value>>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_notes: Option<BTreeMap<String, Vec<NoteEntry>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_headers: Option<BTreeMap<String, Vec<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_header_styles: Option<BTreeMap<String, BTreeMap<String, CellStyle>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_header_rows: Option<BTreeMap<String, Vec<Vec<HeaderCell>>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_col_widths: Option<BTreeMap<String, BTreeMap<String, u32>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_explicit_merges: Option<BTreeMap<String, Vec<BTreeMap<String, MergeInfo>>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extracted_routing: Option<BTreeMap<String, RoutingEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style_palette: Option<Vec<CellStyle>>,
}

impl ParseExcelResult {
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            cancelled: None,
            error: Some(msg.into()),
            engine_used: None,
            file_name: None,
            sheet_names: None,
            active_sheet: None,
            region_order: None,
            table_data: None,
            region_notes: None,
            region_headers: None,
            region_header_styles: None,
            region_header_rows: None,
            region_col_widths: None,
            region_explicit_merges: None,
            extracted_routing: None,
            style_palette: None,
        }
    }

    pub fn cancelled() -> Self {
        Self {
            ok: false,
            cancelled: Some(true),
            error: None,
            engine_used: None,
            file_name: None,
            sheet_names: None,
            active_sheet: None,
            region_order: None,
            table_data: None,
            region_notes: None,
            region_headers: None,
            region_header_styles: None,
            region_header_rows: None,
            region_col_widths: None,
            region_explicit_merges: None,
            extracted_routing: None,
            style_palette: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParseRoutingResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancelled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routing: Option<BTreeMap<String, RoutingEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
}

impl ParseRoutingResult {
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            cancelled: None,
            error: Some(msg.into()),
            routing: None,
            count: None,
        }
    }

    pub fn cancelled() -> Self {
        Self {
            ok: false,
            cancelled: Some(true),
            error: None,
            routing: None,
            count: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ZipItem {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutlookDraft {
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub cc: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub html: String,
}
