use crate::models::{
    CellStyle, MergeInfo, NoteEntry, ParseExcelResult, ParseRoutingResult, RoutingEntry,
};
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const MAX_SCAN_ROWS: usize = 20_000;
pub const MAX_SCAN_COLS: usize = 50;
pub const MAX_EMPTY_TAIL: usize = 400;
pub const COM_MAX_ROWS: usize = 200;
pub const COM_MAX_CELLS: usize = 2500;

const DEFAULT_THEME_PALETTE: [&str; 12] = [
    "#FFFFFF", "#000000", "#E7E6E6", "#44546A",
    "#4472C4", "#ED7D31", "#A5A5A5", "#FFC000",
    "#5B9BD5", "#70AD47", "#0563C1", "#954F72",
];

// Standard OOXML indexed color table matching openpyxl.styles.colors.COLOR_INDEX
const COLOR_INDEX: [&str; 64] = [
    "00000000", "00FFFFFF", "00FF0000", "0000FF00", "000000FF", "00FFFF00", "00FF00FF", "0000FFFF",
    "00000000", "00FFFFFF", "00FF0000", "0000FF00", "000000FF", "00FFFF00", "00FF00FF", "0000FFFF",
    "00800000", "00008000", "00000080", "00808000", "00800080", "00008080", "00C0C0C0", "00808080",
    "009999FF", "00993366", "00FFFFCC", "00CCFFFF", "00660066", "00FF8080", "000066CC", "00CCCCFF",
    "00000080", "00FF00FF", "00FFFF00", "0000FFFF", "00800080", "00800000", "00008080", "000000FF",
    "0000CCFF", "00CCFFFF", "00CCFFCC", "00FFFF99", "0099CCFF", "00FF99CC", "00CC99FF", "00FFCC99",
    "003366FF", "0033CCCC", "0099CC00", "00FFCC00", "00FF9900", "00FF6600", "00666699", "00969696",
    "00003366", "00339966", "00003300", "00333300", "00993300", "00993366", "00333399", "00333333",
];

#[derive(Debug, Clone, Default)]
struct RawColor {
    rgb: Option<String>,
    theme: Option<usize>,
    tint: f64,
    indexed: Option<usize>,
    auto: bool,
}

#[derive(Debug, Clone, Default)]
struct FontDef {
    bold: bool,
    italic: bool,
    color: Option<RawColor>,
}

#[derive(Debug, Clone, Default)]
struct FillDef {
    fg: Option<RawColor>,
    bg: Option<RawColor>,
    has_fill: bool,
}

#[derive(Debug, Clone, Default)]
struct XfDef {
    num_fmt_id: u32,
    font_id: usize,
    fill_id: usize,
    align: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct StylesData {
    custom_num_fmts: HashMap<u32, String>,
    fonts: Vec<FontDef>,
    fills: Vec<FillDef>,
    xfs: Vec<XfDef>,
    dxfs: Vec<CellStyle>,
}

#[derive(Debug, Clone)]
struct CfEntry {
    bounds: Vec<(usize, usize, usize, usize)>, // (min_r, max_r, min_c, max_c) 1-based
    rule_type: String,
    operator: String,
    formulas: Vec<String>,
    text: Option<String>,
    style: CellStyle,
}

#[derive(Debug, Clone)]
pub struct HeaderCol {
    pub name: String,
    pub idx: usize,
}

pub fn format_cell_val_num(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    if v == 0.0 {
        return "0".to_string();
    }
    if v.fract() == 0.0 && v.abs() <= 9_007_199_254_740_991.0 {
        format!("{}", v as i64)
    } else {
        let rounded = (v * 1e10).round() / 1e10;
        if (v - rounded).abs() <= 1e-12 * v.abs().max(1.0) {
            if rounded == 0.0 {
                "0".to_string()
            } else if rounded.fract() == 0.0 && rounded.abs() <= 9_007_199_254_740_991.0 {
                format!("{}", rounded as i64)
            } else {
                format!("{rounded}")
            }
        } else {
            format!("{v}")
        }
    }
}

pub fn is_dark_hex(hex_color: &str) -> bool {
    let h = hex_color.trim_start_matches('#');
    if h.len() != 6 {
        return false;
    }
    let Ok(r) = u8::from_str_radix(&h[0..2], 16) else {
        return false;
    };
    let Ok(g) = u8::from_str_radix(&h[2..4], 16) else {
        return false;
    };
    let Ok(b) = u8::from_str_radix(&h[4..6], 16) else {
        return false;
    };
    let luminance = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
    luminance < 140.0
}

pub fn apply_tint(hex_color: &str, tint: f64) -> String {
    if tint == 0.0 {
        return hex_color.to_string();
    }
    let h = hex_color.trim_start_matches('#');
    if h.len() != 6 {
        return hex_color.to_string();
    }
    let (Ok(r), Ok(g), Ok(b)) = (
        u8::from_str_radix(&h[0..2], 16),
        u8::from_str_radix(&h[2..4], 16),
        u8::from_str_radix(&h[4..6], 16),
    ) else {
        return hex_color.to_string();
    };
    let adj = |c: u8| -> u8 {
        let cf = c as f64;
        let out = if tint > 0.0 {
            (cf + (255.0 - cf) * tint).round()
        } else {
            (cf * (1.0 + tint)).round()
        };
        out.clamp(0.0, 255.0) as u8
    };
    format!("#{:02X}{:02X}{:02X}", adj(r), adj(g), adj(b))
}

fn resolve_raw_color(c: &RawColor, theme_palette: &[String; 12]) -> Option<String> {
    if c.auto {
        return None;
    }
    if let Some(ref rgb) = c.rgb {
        let clean = rgb.trim();
        let hex6 = if clean.len() == 8 {
            if clean.starts_with("00") {
                return None;
            }
            &clean[2..]
        } else {
            clean
        };
        if hex6.len() == 6 && hex6.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Some(format!("#{}", hex6.to_ascii_uppercase()));
        }
    }
    if let Some(t_idx) = c.theme {
        if t_idx < theme_palette.len() {
            return Some(apply_tint(&theme_palette[t_idx], c.tint));
        }
    }
    if let Some(idx) = c.indexed {
        if idx < COLOR_INDEX.len() {
            let raw = COLOR_INDEX[idx];
            let hex6 = if raw.len() == 8 { &raw[2..] } else { raw };
            if hex6.len() == 6 && hex6.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Some(format!("#{}", hex6.to_ascii_uppercase()));
            }
        }
    }
    None
}

fn attr_val(e: &BytesStart<'_>, target: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == target {
            if let Ok(v) = attr.unescape_value() {
                return Some(v.into_owned());
            }
        }
    }
    None
}

fn parse_raw_color_attrs(e: &BytesStart<'_>) -> RawColor {
    let mut c = RawColor::default();
    for attr in e.attributes().flatten() {
        let key = attr.key.local_name();
        let Ok(val) = attr.unescape_value() else {
            continue;
        };
        match key.as_ref() {
            b"rgb" => c.rgb = Some(val.into_owned()),
            b"theme" => c.theme = val.parse::<usize>().ok(),
            b"tint" => c.tint = val.parse::<f64>().unwrap_or(0.0),
            b"indexed" => c.indexed = val.parse::<usize>().ok(),
            b"auto" => c.auto = val == "1" || val.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    c
}

fn read_zip_string<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Option<String> {
    let mut f = archive.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

fn normalize_zip_rel(base_dir: Option<&str>, rel: &str) -> String {
    let normalized_slashes = rel.trim().replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    if !normalized_slashes.starts_with('/') {
        if let Some(base) = base_dir {
            for seg in base.split('/').filter(|s| !s.is_empty()) {
                parts.push(seg);
            }
        }
    }
    for seg in normalized_slashes.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn resolve_zip_path<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    rel_target: &str,
) -> Option<String> {
    let rel_from_xl = normalize_zip_rel(Some("xl"), rel_target);
    let rel_from_root = normalize_zip_rel(None, rel_target);
    let candidates = [rel_from_xl, rel_from_root];
    for c in candidates {
        if !c.is_empty() && archive.by_name(&c).is_ok() {
            return Some(c);
        }
    }
    None
}

fn extract_theme_palette<R: Read + std::io::Seek>(archive: &mut ZipArchive<R>) -> [String; 12] {
    let mut palette = DEFAULT_THEME_PALETTE.map(|s| s.to_string());
    let Some(xml) = read_zip_string(archive, "xl/theme/theme1.xml") else {
        return palette;
    };
    let order: [&[u8]; 12] = [
        b"lt1", b"dk1", b"lt2", b"dk2",
        b"accent1", b"accent2", b"accent3", b"accent4",
        b"accent5", b"accent6", b"hlink", b"folHlink",
    ];

    let mut reader = Reader::from_str(&xml);
    let mut buf = Vec::new();
    let mut in_clr_scheme = false;
    let mut current_idx: Option<usize> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let ln = e.local_name();
                if ln.as_ref() == b"clrScheme" {
                    in_clr_scheme = true;
                } else if in_clr_scheme {
                    if let Some(pos) = order.iter().position(|t| *t == ln.as_ref()) {
                        current_idx = Some(pos);
                    } else if let Some(idx) = current_idx {
                        handle_theme_color_tag(e, &mut palette[idx]);
                    }
                }
            }
            Ok(Event::Empty(ref e)) => {
                if in_clr_scheme {
                    if let Some(idx) = current_idx {
                        handle_theme_color_tag(e, &mut palette[idx]);
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let ln = e.local_name();
                if ln.as_ref() == b"clrScheme" {
                    break;
                } else if in_clr_scheme {
                    if order.iter().any(|t| *t == ln.as_ref()) {
                        current_idx = None;
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    palette
}

fn handle_theme_color_tag(e: &BytesStart<'_>, slot: &mut String) {
    match e.local_name().as_ref() {
        b"srgbClr" => {
            if let Some(v) = attr_val(e, b"val") {
                if v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()) {
                    *slot = format!("#{}", v.to_ascii_uppercase());
                }
            }
        }
        b"sysClr" => {
            if let Some(v) = attr_val(e, b"lastClr") {
                if v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()) {
                    *slot = format!("#{}", v.to_ascii_uppercase());
                }
            }
        }
        _ => {}
    }
}

fn parse_styles_xml<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    theme_palette: &[String; 12],
) -> StylesData {
    let mut styles = StylesData::default();
    let Some(xml) = read_zip_string(archive, "xl/styles.xml") else {
        return styles;
    };

    let mut reader = Reader::from_str(&xml);
    let mut buf = Vec::new();

    #[derive(PartialEq)]
    enum Section {
        None,
        NumFmts,
        Fonts,
        Fills,
        CellXfs,
        Dxfs,
    }

    let mut section = Section::None;
    let mut cur_font: Option<FontDef> = None;
    let mut cur_fill: Option<FillDef> = None;
    let mut cur_fill_pattern_active = false;
    let mut cur_xf: Option<XfDef> = None;
    let mut cur_dxf: Option<CellStyle> = None;
    let mut cur_dxf_fg: Option<String> = None;
    let mut cur_dxf_bg: Option<String> = None;
    let mut cur_dxf_solid = false;
    let mut in_dxf_font = false;
    let mut in_dxf_fill = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let ln = e.local_name();
                match ln.as_ref() {
                    b"numFmts" => section = Section::NumFmts,
                    b"fonts" => section = Section::Fonts,
                    b"fills" => section = Section::Fills,
                    b"cellXfs" => section = Section::CellXfs,
                    b"dxfs" => section = Section::Dxfs,
                    b"numFmt" if section == Section::NumFmts => {
                        if let (Some(id), Some(code)) =
                            (attr_val(e, b"numFmtId").and_then(|v| v.parse().ok()), attr_val(e, b"formatCode"))
                        {
                            styles.custom_num_fmts.insert(id, code);
                        }
                    }
                    b"font" if section == Section::Fonts => cur_font = Some(FontDef::default()),
                    b"font" if section == Section::Dxfs => in_dxf_font = true,
                    b"fill" if section == Section::Fills => {
                        cur_fill = Some(FillDef::default());
                        cur_fill_pattern_active = false;
                    }
                    b"fill" if section == Section::Dxfs => {
                        in_dxf_fill = true;
                        cur_dxf_solid = false;
                    }
                    b"patternFill" if section == Section::Fills => {
                        if let Some(ref mut f) = cur_fill {
                            let pt = attr_val(e, b"patternType").unwrap_or_default();
                            cur_fill_pattern_active = !pt.is_empty() && pt != "none";
                            f.has_fill = cur_fill_pattern_active;
                        }
                    }
                    b"patternFill" if in_dxf_fill => {
                        let pt = attr_val(e, b"patternType").unwrap_or_default();
                        cur_dxf_solid = pt == "solid";
                    }
                    b"xf" if section == Section::CellXfs => {
                        cur_xf = Some(XfDef {
                            num_fmt_id: attr_val(e, b"numFmtId").and_then(|v| v.parse().ok()).unwrap_or(0),
                            font_id: attr_val(e, b"fontId").and_then(|v| v.parse().ok()).unwrap_or(0),
                            fill_id: attr_val(e, b"fillId").and_then(|v| v.parse().ok()).unwrap_or(0),
                            align: None,
                        });
                    }
                    b"dxf" if section == Section::Dxfs => {
                        cur_dxf = Some(CellStyle::default());
                        cur_dxf_fg = None;
                        cur_dxf_bg = None;
                        cur_dxf_solid = false;
                    }
                    b"b" => {
                        let is_true = attr_val(e, b"val").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(true);
                        if is_true {
                            if let Some(ref mut f) = cur_font {
                                f.bold = true;
                            } else if in_dxf_font {
                                if let Some(ref mut d) = cur_dxf {
                                    d.bold = Some(true);
                                }
                            }
                        }
                    }
                    b"i" => {
                        let is_true = attr_val(e, b"val").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(true);
                        if is_true {
                            if let Some(ref mut f) = cur_font {
                                f.italic = true;
                            } else if in_dxf_font {
                                if let Some(ref mut d) = cur_dxf {
                                    d.italic = Some(true);
                                }
                            }
                        }
                    }
                    b"color" => {
                        let rc = parse_raw_color_attrs(e);
                        if let Some(ref mut f) = cur_font {
                            f.color = Some(rc);
                        } else if in_dxf_font {
                            if let Some(ref mut d) = cur_dxf {
                                if let Some(hex) = resolve_raw_color(&rc, theme_palette) {
                                    d.color = Some(hex);
                                }
                            }
                        }
                    }
                    b"fgColor" => {
                        let rc = parse_raw_color_attrs(e);
                        if section == Section::Fills && cur_fill_pattern_active {
                            if let Some(ref mut f) = cur_fill {
                                f.fg = Some(rc);
                            }
                        } else if in_dxf_fill && cur_dxf_fg.is_none() {
                            cur_dxf_fg = resolve_raw_color(&rc, theme_palette);
                        }
                    }
                    b"bgColor" => {
                        let rc = parse_raw_color_attrs(e);
                        if section == Section::Fills && cur_fill_pattern_active {
                            if let Some(ref mut f) = cur_fill {
                                f.bg = Some(rc);
                            }
                        } else if in_dxf_fill && cur_dxf_bg.is_none() {
                            cur_dxf_bg = resolve_raw_color(&rc, theme_palette);
                        }
                    }
                    b"alignment" => {
                        if let Some(ref mut xf) = cur_xf {
                            if let Some(h) = attr_val(e, b"horizontal") {
                                if matches!(h.as_str(), "left" | "center" | "right") {
                                    xf.align = Some(h);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let ln = e.local_name();
                match ln.as_ref() {
                    b"numFmt" if section == Section::NumFmts => {
                        if let (Some(id), Some(code)) =
                            (attr_val(e, b"numFmtId").and_then(|v| v.parse().ok()), attr_val(e, b"formatCode"))
                        {
                            styles.custom_num_fmts.insert(id, code);
                        }
                    }
                    b"xf" if section == Section::CellXfs => {
                        styles.xfs.push(XfDef {
                            num_fmt_id: attr_val(e, b"numFmtId").and_then(|v| v.parse().ok()).unwrap_or(0),
                            font_id: attr_val(e, b"fontId").and_then(|v| v.parse().ok()).unwrap_or(0),
                            fill_id: attr_val(e, b"fillId").and_then(|v| v.parse().ok()).unwrap_or(0),
                            align: None,
                        });
                    }
                    b"b" => {
                        let is_true = attr_val(e, b"val").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(true);
                        if is_true {
                            if let Some(ref mut f) = cur_font {
                                f.bold = true;
                            } else if in_dxf_font {
                                if let Some(ref mut d) = cur_dxf {
                                    d.bold = Some(true);
                                }
                            }
                        }
                    }
                    b"i" => {
                        let is_true = attr_val(e, b"val").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(true);
                        if is_true {
                            if let Some(ref mut f) = cur_font {
                                f.italic = true;
                            } else if in_dxf_font {
                                if let Some(ref mut d) = cur_dxf {
                                    d.italic = Some(true);
                                }
                            }
                        }
                    }
                    b"color" => {
                        let rc = parse_raw_color_attrs(e);
                        if let Some(ref mut f) = cur_font {
                            f.color = Some(rc);
                        } else if in_dxf_font {
                            if let Some(ref mut d) = cur_dxf {
                                if let Some(hex) = resolve_raw_color(&rc, theme_palette) {
                                    d.color = Some(hex);
                                }
                            }
                        }
                    }
                    b"patternFill" if section == Section::Fills => {
                        if let Some(ref mut f) = cur_fill {
                            let pt = attr_val(e, b"patternType").unwrap_or_default();
                            f.has_fill = !pt.is_empty() && pt != "none";
                        }
                    }
                    b"patternFill" if in_dxf_fill => {
                        let pt = attr_val(e, b"patternType").unwrap_or_default();
                        cur_dxf_solid = pt == "solid";
                    }
                    b"fgColor" => {
                        let rc = parse_raw_color_attrs(e);
                        if section == Section::Fills && cur_fill_pattern_active {
                            if let Some(ref mut f) = cur_fill {
                                f.fg = Some(rc);
                            }
                        } else if in_dxf_fill && cur_dxf_fg.is_none() {
                            cur_dxf_fg = resolve_raw_color(&rc, theme_palette);
                        }
                    }
                    b"bgColor" => {
                        let rc = parse_raw_color_attrs(e);
                        if section == Section::Fills && cur_fill_pattern_active {
                            if let Some(ref mut f) = cur_fill {
                                f.bg = Some(rc);
                            }
                        } else if in_dxf_fill && cur_dxf_bg.is_none() {
                            cur_dxf_bg = resolve_raw_color(&rc, theme_palette);
                        }
                    }
                    b"alignment" => {
                        if let Some(ref mut xf) = cur_xf {
                            if let Some(h) = attr_val(e, b"horizontal") {
                                if matches!(h.as_str(), "left" | "center" | "right") {
                                    xf.align = Some(h);
                                }
                            }
                        }
                    }
                    b"font" if section == Section::Fonts => styles.fonts.push(FontDef::default()),
                    b"fill" if section == Section::Fills => styles.fills.push(FillDef::default()),
                    b"dxf" if section == Section::Dxfs => styles.dxfs.push(CellStyle::default()),
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let ln = e.local_name();
                match ln.as_ref() {
                    b"numFmts" | b"fonts" | b"fills" | b"cellXfs" | b"dxfs" => {
                        section = Section::None;
                    }
                    b"font" if section == Section::Fonts => {
                        if let Some(f) = cur_font.take() {
                            styles.fonts.push(f);
                        }
                    }
                    b"font" if section == Section::Dxfs => in_dxf_font = false,
                    b"fill" if section == Section::Fills => {
                        if let Some(f) = cur_fill.take() {
                            styles.fills.push(f);
                        }
                        cur_fill_pattern_active = false;
                    }
                    b"fill" if section == Section::Dxfs => {
                        in_dxf_fill = false;
                    }
                    b"xf" if section == Section::CellXfs => {
                        if let Some(xf) = cur_xf.take() {
                            styles.xfs.push(xf);
                        }
                    }
                    b"dxf" if section == Section::Dxfs => {
                        if let Some(mut d) = cur_dxf.take() {
                            d.bg = if cur_dxf_solid {
                                cur_dxf_fg.take().or_else(|| cur_dxf_bg.take())
                            } else {
                                cur_dxf_bg.take().or_else(|| cur_dxf_fg.take())
                            };
                            styles.dxfs.push(d);
                        } else {
                            cur_dxf_fg = None;
                            cur_dxf_bg = None;
                        }
                        cur_dxf_solid = false;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    styles
}

fn is_date_num_fmt(num_fmt_id: u32, custom_fmts: &HashMap<u32, String>) -> bool {
    if matches!(num_fmt_id, 14..=22 | 45..=47) {
        return true;
    }
    if let Some(code) = custom_fmts.get(&num_fmt_id) {
        let low = code.to_ascii_lowercase();
        if low.contains("general") {
            return false;
        }
        // Strip quoted literals and color brackets before checking date tokens
        let mut stripped = String::with_capacity(low.len());
        let mut in_quotes = false;
        let mut in_brackets = false;
        for ch in low.chars() {
            if ch == '"' {
                in_quotes = !in_quotes;
                continue;
            }
            if !in_quotes && ch == '[' {
                in_brackets = true;
                continue;
            }
            if !in_quotes && ch == ']' {
                in_brackets = false;
                continue;
            }
            if !in_quotes && !in_brackets {
                stripped.push(ch);
            }
        }
        return stripped.contains('y') || (stripped.contains('d') && stripped.contains('m'));
    }
    false
}

pub fn format_excel_serial_date(serial: f64) -> Option<String> {
    if !serial.is_finite() || serial < 1.0 || serial >= 2_958_466.0 {
        return None;
    }
    // Excel 1900 date system: serial 1 = 1900-01-01, with fictional 1900-02-29 at serial 60
    let days_int = serial.floor() as i64;
    let adj_days = if days_int > 60 { days_int - 1 } else { days_int };
    // Days since 1970-01-01: 1900-01-01 is -25567 days before 1970-01-01 (with 1-based offset -> -25568)
    let unix_days = adj_days - 25568;
    // Howard Hinnant's civil_from_days algorithm
    let z = unix_days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    Some(format!("{year:04}-{m:02}-{d:02}"))
}

fn parse_shared_strings<R: Read + std::io::Seek>(archive: &mut ZipArchive<R>) -> Vec<String> {
    let mut strings = Vec::new();
    let Ok(zf) = archive.by_name("xl/sharedStrings.xml") else {
        return strings;
    };
    let mut reader = Reader::from_reader(BufReader::new(zf));
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut in_si = false;
    let mut in_t = false;
    let mut in_rph = false;
    let mut current = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"si" => {
                    in_si = true;
                    in_rph = false;
                    current.clear();
                }
                b"rPh" if in_si => in_rph = true,
                b"t" if in_si && !in_rph => in_t = true,
                _ => {}
            },
            Ok(Event::Empty(ref e)) => {
                if e.local_name().as_ref() == b"si" {
                    strings.push(String::new());
                }
            }
            Ok(Event::Text(ref e)) if in_si && in_t && !in_rph => {
                if let Ok(t) = e.unescape() {
                    current.push_str(&t);
                }
            }
            Ok(Event::CData(ref e)) if in_si && in_t && !in_rph => {
                if let Ok(t) = e.decode() {
                    current.push_str(&t);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"rPh" => in_rph = false,
                b"t" => in_t = false,
                b"si" => {
                    in_si = false;
                    in_t = false;
                    in_rph = false;
                    strings.push(std::mem::take(&mut current));
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    strings
}

fn parse_workbook_sheets(
    archive: &mut ZipArchive<File>,
) -> Result<Vec<(String, String)>, String> {
    let wb_xml = read_zip_string(archive, "xl/workbook.xml")
        .ok_or_else(|| "Invalid .xlsx file: missing xl/workbook.xml".to_string())?;
    let rels_xml = read_zip_string(archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();

    let mut rel_map: HashMap<String, String> = HashMap::new();
    if !rels_xml.is_empty() {
        let mut reader = Reader::from_str(&rels_xml);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e))
                    if e.local_name().as_ref() == b"Relationship" =>
                {
                    if let (Some(id), Some(target)) = (attr_val(e, b"Id"), attr_val(e, b"Target")) {
                        rel_map.insert(id, target);
                    }
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }

    let mut sheets = Vec::new();
    let mut reader = Reader::from_str(&wb_xml);
    let mut buf = Vec::new();
    let mut idx_fallback = 1usize;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e))
                if e.local_name().as_ref() == b"sheet" =>
            {
                let name = attr_val(e, b"name").unwrap_or_else(|| format!("Sheet{idx_fallback}"));
                let rid = attr_val(e, b"id").unwrap_or_default();
                let target = rel_map
                    .get(&rid)
                    .cloned()
                    .unwrap_or_else(|| format!("worksheets/sheet{idx_fallback}.xml"));
                if let Some(zip_path) = resolve_zip_path(archive, &target) {
                    sheets.push((name, zip_path));
                }
                idx_fallback += 1;
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    if sheets.is_empty() {
        return Err("Workbook contains no sheets.".to_string());
    }
    Ok(sheets)
}

fn parse_cell_ref(r: &str) -> Option<(usize, usize)> {
    let mut col_idx: usize = 0;
    let mut row_idx: usize = 0;
    let mut seen_col = false;
    let mut seen_row = false;
    for b in r.bytes() {
        if b.is_ascii_alphabetic() {
            seen_col = true;
            let digit = (b.to_ascii_uppercase() - b'A') as usize + 1;
            col_idx = col_idx.checked_mul(26)?.checked_add(digit)?;
        } else if b.is_ascii_digit() {
            seen_row = true;
            let digit = (b - b'0') as usize;
            row_idx = row_idx.checked_mul(10)?.checked_add(digit)?;
        }
    }
    if seen_col && seen_row && row_idx > 0 && col_idx > 0 {
        Some((row_idx - 1, col_idx - 1))
    } else {
        None
    }
}

fn parse_range_ref(range_str: &str) -> Option<(usize, usize, usize, usize)> {
    let clean = range_str.trim();
    if let Some((a, b)) = clean.split_once(':') {
        let (r1, c1) = parse_cell_ref(a)?;
        let (r2, c2) = parse_cell_ref(b)?;
        Some((r1.min(r2) + 1, r1.max(r2) + 1, c1.min(c2) + 1, c1.max(c2) + 1))
    } else {
        let (r, c) = parse_cell_ref(clean)?;
        Some((r + 1, r + 1, c + 1, c + 1))
    }
}

fn matches_cf_rule(entry: &CfEntry, raw_num: Option<f64>, str_val: &str) -> bool {
    let low_val = str_val.to_ascii_lowercase();
    if let Some(ref txt) = entry.text {
        let t_low = txt.to_ascii_lowercase();
        match entry.rule_type.as_str() {
            "containsText" => return !t_low.is_empty() && low_val.contains(&t_low),
            "notContainsText" => return !t_low.is_empty() && !low_val.contains(&t_low),
            "beginsWith" => return !t_low.is_empty() && low_val.starts_with(&t_low),
            "endsWith" => return !t_low.is_empty() && low_val.ends_with(&t_low),
            _ => {}
        }
    }
    if entry.rule_type == "cellIs" && !entry.formulas.is_empty() {
        let target = entry.formulas[0].trim().trim_matches('"');
        if entry.operator == "equal" {
            if low_val == target.to_ascii_lowercase() {
                return true;
            }
            if let (Some(nv), Ok(nt)) = (raw_num, target.parse::<f64>()) {
                return nv == nt;
            }
            return false;
        }
        let (Some(nv), Ok(nt)) = (raw_num, target.parse::<f64>()) else {
            return false;
        };
        return match entry.operator.as_str() {
            "lessThan" => nv < nt,
            "lessThanOrEqual" => nv <= nt,
            "greaterThan" => nv > nt,
            "greaterThanOrEqual" => nv >= nt,
            "notEqual" => nv != nt,
            "between" | "notBetween" if entry.formulas.len() >= 2 => {
                let Ok(nt2) = entry.formulas[1].trim().trim_matches('"').parse::<f64>() else {
                    return false;
                };
                let lo = nt.min(nt2);
                let hi = nt.max(nt2);
                let in_rng = nv >= lo && nv <= hi;
                if entry.operator == "between" {
                    in_rng
                } else {
                    !in_rng
                }
            }
            _ => false,
        };
    }
    false
}

fn extract_cell_style_from_xf(
    xf_idx: usize,
    row_1: usize,
    col_1: usize,
    raw_num: Option<f64>,
    str_val: &str,
    styles: &StylesData,
    theme_palette: &[String; 12],
    cf_entries: &[CfEntry],
) -> Option<CellStyle> {
    let mut st = CellStyle::default();
    let mut has_any = false;

    if let Some(xf) = styles.xfs.get(xf_idx) {
        if let Some(fill) = styles.fills.get(xf.fill_id) {
            if fill.has_fill {
                if let Some(ref fg) = fill.fg {
                    if let Some(hex) = resolve_raw_color(fg, theme_palette) {
                        st.bg = Some(hex);
                        has_any = true;
                    }
                }
            }
        }
        if let Some(font) = styles.fonts.get(xf.font_id) {
            if let Some(ref fc) = font.color {
                if let Some(hex) = resolve_raw_color(fc, theme_palette) {
                    st.color = Some(hex);
                    has_any = true;
                }
            }
            if font.bold {
                st.bold = Some(true);
                has_any = true;
            }
            if font.italic {
                st.italic = Some(true);
                has_any = true;
            }
        }
        if let Some(ref al) = xf.align {
            st.align = Some(al.clone());
            has_any = true;
        }
    }

    for cf in cf_entries {
        let in_rng = cf
            .bounds
            .iter()
            .any(|&(r1, r2, c1, c2)| row_1 >= r1 && row_1 <= r2 && col_1 >= c1 && col_1 <= c2);
        if in_rng && matches_cf_rule(cf, raw_num, str_val) {
            if let Some(ref bg) = cf.style.bg {
                st.bg = Some(bg.clone());
                has_any = true;
            }
            if let Some(ref col) = cf.style.color {
                st.color = Some(col.clone());
                has_any = true;
            }
            if cf.style.bold == Some(true) {
                st.bold = Some(true);
                has_any = true;
            }
            if cf.style.italic == Some(true) {
                st.italic = Some(true);
                has_any = true;
            }
        }
    }

    if has_any {
        Some(st)
    } else {
        None
    }
}

pub fn find_header_row(grid: &[Vec<String>]) -> Option<(usize, Vec<HeaderCol>)> {
    for (r, row) in grid.iter().enumerate() {
        let mut has_rse = false;
        let mut non_empty = 0usize;
        let mut cols = Vec::new();
        for (idx, val) in row.iter().enumerate() {
            if !val.is_empty() {
                non_empty += 1;
                if val.eq_ignore_ascii_case("rse") || val.eq_ignore_ascii_case("region") {
                    has_rse = true;
                }
                cols.push(HeaderCol {
                    name: val.clone(),
                    idx,
                });
            }
        }
        if has_rse && non_empty >= 2 {
            return Some((r, cols));
        }
    }
    None
}

fn is_territory_code_token(val: &str) -> bool {
    let bytes = val.trim().as_bytes();
    bytes.len() == 4
        && bytes[0].is_ascii_alphabetic()
        && bytes[1].is_ascii_digit()
        && bytes[2].is_ascii_digit()
        && bytes[3].is_ascii_digit()
}

fn infer_region_prefix(code_val: &str) -> Option<String> {
    let chars: Vec<char> = code_val.trim().chars().collect();
    let mut idx = 0usize;
    while idx < chars.len() && chars[idx].is_ascii_alphabetic() {
        idx += 1;
    }
    if idx > 0 && idx < chars.len() && chars[idx].is_ascii_digit() {
        let prefix: String = chars[..=idx].iter().collect();
        Some(prefix.to_ascii_uppercase())
    } else {
        None
    }
}

fn is_note_row_text(val: &str) -> bool {
    let low = val.to_ascii_lowercase();
    if low.contains("did not select") || low.contains("not selected") {
        return true;
    }
    if let Some(pos) = low.find("note") {
        let rest = low[pos + 4..].trim_start();
        if rest.starts_with(':') {
            return true;
        }
    }
    false
}

fn contains_word_total(first_two_lower: &str) -> bool {
    first_two_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == "total")
}

pub fn build_regions_from_grid(
    grid: &[Vec<String>],
    style_grid: &[Vec<Option<CellStyle>>],
    merge_master: &HashMap<String, (usize, usize)>,
    merge_covered: &HashSet<String>,
    header_row_idx: usize,
    mut header_cols: Vec<HeaderCol>,
    sheet_names: Vec<String>,
    active_sheet: String,
    engine_used: &str,
) -> ParseExcelResult {
    let mut region_order: Vec<String> = Vec::new();
    let mut table_data: BTreeMap<String, Vec<BTreeMap<String, Value>>> = BTreeMap::new();
    let mut region_notes: BTreeMap<String, Vec<NoteEntry>> = BTreeMap::new();
    let mut region_headers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut region_header_styles: BTreeMap<String, BTreeMap<String, CellStyle>> = BTreeMap::new();
    let mut region_explicit_merges: BTreeMap<String, Vec<BTreeMap<String, MergeInfo>>> =
        BTreeMap::new();
    let mut extracted_routing: BTreeMap<String, RoutingEntry> = BTreeMap::new();

    let mut style_palette: Vec<CellStyle> = Vec::new();
    let mut style_to_id: HashMap<CellStyle, usize> = HashMap::new();

    let mut intern_style = |st: &CellStyle| -> Option<usize> {
        let mut compact = CellStyle::default();
        if let Some(ref bg) = st.bg {
            if !bg.eq_ignore_ascii_case("#FFFFFF") {
                compact.bg = Some(bg.clone());
            }
        }
        if let Some(ref fg) = st.color {
            if !fg.eq_ignore_ascii_case("#000000") {
                compact.color = Some(fg.clone());
            }
        }
        if st.bold == Some(true) {
            compact.bold = Some(true);
        }
        if st.italic == Some(true) {
            compact.italic = Some(true);
        }
        if let Some(ref al) = st.align {
            compact.align = Some(al.clone());
        }
        if compact.bg.is_none()
            && compact.color.is_none()
            && compact.bold.is_none()
            && compact.italic.is_none()
            && compact.align.is_none()
        {
            return None;
        }
        if let Some(&id) = style_to_id.get(&compact) {
            return Some(id);
        }
        let id = style_palette.len();
        style_palette.push(compact.clone());
        style_to_id.insert(compact, id);
        Some(id)
    };

    let mut current_region = String::new();
    let mut current_header_row_idx = header_row_idx;
    let mut last_group_vals: HashMap<String, String> = HashMap::new();

    let is_group_col = |low: &str| {
        matches!(
            low,
            "rse" | "region" | "ase" | "specialty" | "speciality" | "zone" | "territory"
        )
    };
    let is_routing_col = |low: &str| matches!(low, "to" | "cc" | "cc: zsi" | "fixed cc");

    for r in (header_row_idx + 1)..grid.len() {
        let row = &grid[r];
        let non_empty: Vec<&str> = row.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect();
        if non_empty.is_empty() {
            continue;
        }

        let matches_header = header_cols
            .iter()
            .filter(|h| {
                h.idx < row.len()
                    && !row[h.idx].is_empty()
                    && row[h.idx].eq_ignore_ascii_case(&h.name)
            })
            .count();
        if matches_header >= 2 {
            header_cols = row
                .iter()
                .enumerate()
                .filter(|(_, v)| !v.is_empty())
                .map(|(idx, v)| HeaderCol {
                    name: v.clone(),
                    idx,
                })
                .collect();
            current_header_row_idx = r;
            last_group_vals.clear();
            continue;
        }

        let first_two = non_empty
            .iter()
            .take(2)
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        if contains_word_total(&first_two) && !non_empty.iter().any(|v| is_territory_code_token(v))
        {
            continue;
        }

        if let Some(note_idx) = row.iter().position(|v| is_note_row_text(v)) {
            if !current_region.is_empty() {
                let label = row[note_idx].clone();
                let detail = row[note_idx + 1..]
                    .iter()
                    .filter(|v| !v.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                region_notes
                    .entry(current_region.clone())
                    .or_default()
                    .push(NoteEntry { label, detail });
            }
            continue;
        }

        let mut row_vals: HashMap<String, String> = HashMap::new();
        let mut row_style_ids: serde_json::Map<String, Value> = serde_json::Map::new();
        let mut row_merge_info: BTreeMap<String, MergeInfo> = BTreeMap::new();

        let mut active_non_routing: HashSet<usize> = HashSet::new();
        for h in &header_cols {
            if !is_routing_col(&h.name.to_ascii_lowercase()) {
                active_non_routing.insert(h.idx);
            }
        }

        for h in &header_cols {
            let val = row.get(h.idx).cloned().unwrap_or_default();
            row_vals.insert(h.name.clone(), val);
            if let Some(Some(st)) = style_grid.get(r).and_then(|sr| sr.get(h.idx)) {
                if let Some(sid) = intern_style(st) {
                    row_style_ids.insert(h.name.clone(), json!(sid));
                }
            }
            if active_non_routing.contains(&h.idx) {
                let key = format!("{r}:{}", h.idx);
                if let Some(&(rs, cs)) = merge_master.get(&key) {
                    row_merge_info.insert(
                        h.name.clone(),
                        MergeInfo {
                            rs: Some(rs),
                            cs: Some(cs),
                            covered: None,
                        },
                    );
                } else if merge_covered.contains(&key) {
                    row_merge_info.insert(
                        h.name.clone(),
                        MergeInfo {
                            rs: None,
                            cs: None,
                            covered: Some(true),
                        },
                    );
                }
            }
        }

        let rse_col_name = header_cols
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case("rse") || h.name.eq_ignore_ascii_case("region"))
            .map(|h| h.name.clone());

        let mut reg_val = rse_col_name
            .as_ref()
            .and_then(|n| row_vals.get(n))
            .cloned()
            .unwrap_or_default();

        if reg_val.is_empty() {
            let code_col_name = header_cols
                .iter()
                .find(|h| {
                    let low = h.name.to_ascii_lowercase();
                    matches!(low.as_str(), "ase" | "mpe" | "t.code" | "tcode" | "territory")
                })
                .map(|h| h.name.clone());
            let code_val = code_col_name
                .as_ref()
                .and_then(|n| row_vals.get(n))
                .map(|s| s.as_str())
                .unwrap_or("");
            if let Some(pref) = infer_region_prefix(code_val) {
                reg_val = pref;
            } else if !current_region.is_empty() {
                reg_val = current_region.clone();
            }
        }

        if reg_val.is_empty() {
            continue;
        }

        if reg_val != current_region {
            current_region = reg_val;
            last_group_vals.clear();
        }
        if let Some(ref rse_name) = rse_col_name {
            row_vals.insert(rse_name.clone(), current_region.clone());
        }

        for h in &header_cols {
            let low = h.name.to_ascii_lowercase();
            if is_group_col(&low) {
                let cur_v = row_vals.get(&h.name).cloned().unwrap_or_default();
                if !cur_v.is_empty() {
                    last_group_vals.insert(low, cur_v);
                } else if let Some(prev_v) = last_group_vals.get(&low) {
                    row_vals.insert(h.name.clone(), prev_v.clone());
                }
            }
        }

        if !table_data.contains_key(&current_region) {
            region_order.push(current_region.clone());
            table_data.insert(current_region.clone(), Vec::new());
            region_headers.insert(
                current_region.clone(),
                header_cols
                    .iter()
                    .filter(|h| !is_routing_col(&h.name.to_ascii_lowercase()))
                    .map(|h| h.name.clone())
                    .collect(),
            );
            let mut hdr_styles = BTreeMap::new();
            for h in &header_cols {
                if let Some(Some(hs)) = style_grid
                    .get(current_header_row_idx)
                    .and_then(|sr| sr.get(h.idx))
                {
                    let mut hs_copy = hs.clone();
                    if let Some(ref bg) = hs_copy.bg {
                        if hs_copy.color.is_none() && is_dark_hex(bg) {
                            hs_copy.color = Some("#FFFFFF".to_string());
                        }
                    }
                    hdr_styles.insert(h.name.clone(), hs_copy);
                }
            }
            region_header_styles.insert(current_region.clone(), hdr_styles);
            region_explicit_merges.insert(current_region.clone(), Vec::new());
        }

        let find_ci = |target_low: &str| -> Option<String> {
            header_cols
                .iter()
                .find(|h| h.name.trim().eq_ignore_ascii_case(target_low))
                .and_then(|h| row_vals.get(&h.name))
                .filter(|s| !s.is_empty())
                .cloned()
        };
        let find_contains_ci = |needle_low: &str| -> Option<String> {
            header_cols
                .iter()
                .find(|h| h.name.to_ascii_lowercase().contains(needle_low))
                .and_then(|h| row_vals.get(&h.name))
                .filter(|s| !s.is_empty())
                .cloned()
        };

        if let Some(tv) = find_ci("to") {
            extracted_routing.entry(current_region.clone()).or_default().to = Some(tv);
        }

        let mut cc_parts = Vec::new();
        if let Some(v) = find_ci("cc: zsi").or_else(|| find_contains_ci("zsi")) {
            cc_parts.push(v);
        }
        if let Some(v) = find_ci("fixed cc").or_else(|| find_contains_ci("fixed")) {
            cc_parts.push(v);
        }
        if !cc_parts.is_empty() {
            extracted_routing.entry(current_region.clone()).or_default().cc =
                Some(cc_parts.join("; "));
        } else if let Some(v) = find_ci("cc") {
            extracted_routing.entry(current_region.clone()).or_default().cc = Some(v);
        }

        let rem_low = find_ci("remarks")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let is_red_row = rem_low.contains("0 steps") || rem_low.contains("immediate attention");

        let mut row_obj: BTreeMap<String, Value> = BTreeMap::new();
        for (k, v) in row_vals {
            row_obj.insert(k, Value::String(v));
        }
        row_obj.insert("isRedRow".to_string(), Value::Bool(is_red_row));
        if !row_style_ids.is_empty() {
            row_obj.insert("_s".to_string(), Value::Object(row_style_ids));
        }

        table_data.get_mut(&current_region).unwrap().push(row_obj);
        region_explicit_merges
            .get_mut(&current_region)
            .unwrap()
            .push(row_merge_info);
    }

    if table_data.is_empty() {
        return ParseExcelResult::err("No valid region rows found in this sheet.");
    }

    ParseExcelResult {
        ok: true,
        cancelled: None,
        error: None,
        engine_used: Some(engine_used.to_string()),
        file_name: None,
        sheet_names: Some(sheet_names),
        active_sheet: Some(active_sheet),
        region_order: Some(region_order),
        table_data: Some(table_data),
        region_notes: Some(region_notes),
        region_headers: Some(region_headers),
        region_header_styles: Some(region_header_styles),
        region_explicit_merges: Some(region_explicit_merges),
        extracted_routing: Some(extracted_routing),
        style_palette: Some(style_palette),
    }
}

pub fn parse_xlsx_fast(
    file_path: &Path,
    requested_sheet: Option<&str>,
    cancel_flag: &AtomicBool,
) -> (ParseExcelResult, usize, usize, usize) {
    let Ok(file) = File::open(file_path) else {
        return (ParseExcelResult::err("Failed to open Excel file."), 0, 0, 0);
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return (
            ParseExcelResult::err("Invalid Excel archive (.xlsx/.xlsm expected)."),
            0,
            0,
            0,
        );
    };

    let sheets = match parse_workbook_sheets(&mut archive) {
        Ok(s) => s,
        Err(e) => return (ParseExcelResult::err(e), 0, 0, 0),
    };

    let sheet_names: Vec<String> = sheets.iter().map(|(n, _)| n.clone()).collect();
    let (active_sheet, sheet_zip_path) = requested_sheet
        .and_then(|req| sheets.iter().find(|(n, _)| n == req))
        .cloned()
        .unwrap_or_else(|| sheets[0].clone());

    let theme_palette = extract_theme_palette(&mut archive);
    let styles = parse_styles_xml(&mut archive, &theme_palette);
    let shared_strings = parse_shared_strings(&mut archive);

    let Ok(zf) = archive.by_name(&sheet_zip_path) else {
        return (
            ParseExcelResult::err(format!("Could not open worksheet '{active_sheet}'.")),
            0,
            0,
            0,
        );
    };

    let mut reader = Reader::from_reader(BufReader::new(zf));
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();

    #[derive(Clone)]
    struct SparseCell {
        col: usize,
        val: String,
        raw_num: Option<f64>,
        xf_idx: usize,
    }

    let mut sparse_rows: Vec<Vec<SparseCell>> = Vec::new();
    let mut last_non_empty_r: Option<usize> = None;
    let mut last_non_empty_c: usize = 0;
    let mut empty_streak: usize = 0;
    let mut current_row_idx: usize = 0;
    let mut current_row_cells: Vec<SparseCell> = Vec::new();
    let mut last_col_in_row: Option<usize> = None;
    let mut row_has_non_empty = false;

    let mut in_cell = false;
    let mut cell_col: usize = 0;
    let mut cell_type = String::new();
    let mut cell_xf: usize = 0;
    let mut in_v = false;
    let mut in_is = false;
    let mut in_is_t = false;
    let mut in_is_rph = false;
    let mut val_buf = String::new();

    let mut merge_ranges: Vec<(usize, usize, usize, usize)> = Vec::new(); // 0-based (r1, r2, c1, c2)
    let mut cf_entries: Vec<CfEntry> = Vec::new();
    let mut cur_cf_bounds: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut cur_cf_rule: Option<CfEntry> = None;
    let mut in_cf_formula = false;
    let mut formula_buf = String::new();
    let mut stop_sheet_data = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let ln = e.local_name();
                match ln.as_ref() {
                    b"row" if !stop_sheet_data => {
                        if let Some(r_str) = attr_val(e, b"r") {
                            if let Ok(r_1) = r_str.parse::<usize>() {
                                current_row_idx = r_1.saturating_sub(1);
                            }
                        }
                        if current_row_idx >= MAX_SCAN_ROWS {
                            stop_sheet_data = true;
                        } else {
                            if cancel_flag.load(Ordering::Relaxed) {
                                return (ParseExcelResult::cancelled(), 0, 0, 0);
                            }
                            current_row_cells.clear();
                            last_col_in_row = None;
                            row_has_non_empty = false;
                        }
                    }
                    b"c" if !stop_sheet_data => {
                        in_cell = true;
                        val_buf.clear();
                        in_v = false;
                        in_is = false;
                        in_is_t = false;
                        in_is_rph = false;
                        cell_type = attr_val(e, b"t").unwrap_or_default();
                        cell_xf = attr_val(e, b"s")
                            .and_then(|s| s.parse::<usize>().ok())
                            .unwrap_or(0);
                        cell_col = attr_val(e, b"r")
                            .and_then(|r| parse_cell_ref(&r).map(|(rr, cc)| {
                                current_row_idx = rr;
                                cc
                            }))
                            .unwrap_or_else(|| last_col_in_row.map(|c| c + 1).unwrap_or(0));
                        last_col_in_row = Some(cell_col);
                    }
                    b"v" if in_cell => {
                        in_v = true;
                        val_buf.clear();
                    }
                    b"is" if in_cell => {
                        in_is = true;
                        in_is_rph = false;
                        val_buf.clear();
                    }
                    b"rPh" if in_cell && in_is => {
                        in_is_rph = true;
                    }
                    b"t" if in_cell && in_is && !in_is_rph => {
                        in_is_t = true;
                    }
                    b"mergeCell" => {
                        if let Some(ref_str) = attr_val(e, b"ref") {
                            if let Some((r1, r2, c1, c2)) = parse_range_ref(&ref_str) {
                                merge_ranges.push((r1 - 1, r2 - 1, c1 - 1, c2 - 1));
                            }
                        }
                    }
                    b"conditionalFormatting" => {
                        cur_cf_bounds.clear();
                        if let Some(sqref) = attr_val(e, b"sqref") {
                            for part in sqref.split_whitespace() {
                                if let Some(b) = parse_range_ref(part) {
                                    cur_cf_bounds.push(b);
                                }
                            }
                        }
                    }
                    b"cfRule" if !cur_cf_bounds.is_empty() => {
                        let dxf_id = attr_val(e, b"dxfId").and_then(|v| v.parse::<usize>().ok());
                        if let Some(st) = dxf_id.and_then(|id| styles.dxfs.get(id)).cloned() {
                            cur_cf_rule = Some(CfEntry {
                                bounds: cur_cf_bounds.clone(),
                                rule_type: attr_val(e, b"type").unwrap_or_default(),
                                operator: attr_val(e, b"operator").unwrap_or_default(),
                                formulas: Vec::new(),
                                text: attr_val(e, b"text"),
                                style: st,
                            });
                        }
                    }
                    b"formula" if cur_cf_rule.is_some() => {
                        in_cf_formula = true;
                        formula_buf.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let ln = e.local_name();
                match ln.as_ref() {
                    b"row" if !stop_sheet_data => {
                        if let Some(r_str) = attr_val(e, b"r") {
                            if let Ok(r_1) = r_str.parse::<usize>() {
                                current_row_idx = r_1.saturating_sub(1);
                            }
                        }
                        if current_row_idx >= MAX_SCAN_ROWS {
                            stop_sheet_data = true;
                        } else {
                            empty_streak += 1;
                            if last_non_empty_r.is_some() && empty_streak >= MAX_EMPTY_TAIL {
                                stop_sheet_data = true;
                            }
                            current_row_idx += 1;
                        }
                    }
                    b"c" if !stop_sheet_data => {
                        let xf = attr_val(e, b"s")
                            .and_then(|s| s.parse::<usize>().ok())
                            .unwrap_or(0);
                        let col = attr_val(e, b"r")
                            .and_then(|r| parse_cell_ref(&r).map(|(rr, cc)| {
                                current_row_idx = rr;
                                cc
                            }))
                            .unwrap_or_else(|| last_col_in_row.map(|c| c + 1).unwrap_or(0));
                        last_col_in_row = Some(col);
                        if col < MAX_SCAN_COLS && xf > 0 {
                            current_row_cells.push(SparseCell {
                                col,
                                val: String::new(),
                                raw_num: None,
                                xf_idx: xf,
                            });
                        }
                    }
                    b"mergeCell" => {
                        if let Some(ref_str) = attr_val(e, b"ref") {
                            if let Some((r1, r2, c1, c2)) = parse_range_ref(&ref_str) {
                                merge_ranges.push((r1 - 1, r2 - 1, c1 - 1, c2 - 1));
                            }
                        }
                    }
                    b"cfRule" if !cur_cf_bounds.is_empty() => {
                        let dxf_id = attr_val(e, b"dxfId").and_then(|v| v.parse::<usize>().ok());
                        if let Some(st) = dxf_id.and_then(|id| styles.dxfs.get(id)).cloned() {
                            cf_entries.push(CfEntry {
                                bounds: cur_cf_bounds.clone(),
                                rule_type: attr_val(e, b"type").unwrap_or_default(),
                                operator: attr_val(e, b"operator").unwrap_or_default(),
                                formulas: Vec::new(),
                                text: attr_val(e, b"text"),
                                style: st,
                            });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                if (in_v || (in_is && in_is_t && !in_is_rph)) && in_cell {
                    if let Ok(t) = e.unescape() {
                        val_buf.push_str(&t);
                    }
                } else if in_cf_formula {
                    if let Ok(t) = e.unescape() {
                        formula_buf.push_str(&t);
                    }
                }
            }
            Ok(Event::CData(ref e)) => {
                if (in_v || (in_is && in_is_t && !in_is_rph)) && in_cell {
                    if let Ok(t) = e.decode() {
                        val_buf.push_str(&t);
                    }
                } else if in_cf_formula {
                    if let Ok(t) = e.decode() {
                        formula_buf.push_str(&t);
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let ln = e.local_name();
                match ln.as_ref() {
                    b"v" => in_v = false,
                    b"rPh" => in_is_rph = false,
                    b"t" => in_is_t = false,
                    b"is" => {
                        in_is = false;
                        in_is_rph = false;
                    }
                    b"c" if in_cell => {
                        in_cell = false;
                        if cell_col < MAX_SCAN_COLS {
                            let mut raw_num = None;
                            let display_val = match cell_type.as_str() {
                                "s" => val_buf
                                    .trim()
                                    .parse::<usize>()
                                    .ok()
                                    .and_then(|i| shared_strings.get(i))
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_default(),
                                "inlineStr" | "str" | "e" => val_buf.trim().to_string(),
                                "b" => match val_buf.trim() {
                                    "1" => "TRUE".to_string(),
                                    "0" => "FALSE".to_string(),
                                    other => other.to_string(),
                                },
                                _ => {
                                    let trimmed = val_buf.trim();
                                    if trimmed.is_empty() {
                                        String::new()
                                    } else if let Ok(num) = trimmed.parse::<f64>() {
                                        raw_num = Some(num);
                                        let num_fmt_id = styles
                                            .xfs
                                            .get(cell_xf)
                                            .map(|xf| xf.num_fmt_id)
                                            .unwrap_or(0);
                                        if is_date_num_fmt(num_fmt_id, &styles.custom_num_fmts) {
                                            format_excel_serial_date(num)
                                                .unwrap_or_else(|| format_cell_val_num(num))
                                        } else {
                                            format_cell_val_num(num)
                                        }
                                    } else {
                                        trimmed.to_string()
                                    }
                                }
                            };
                            if !display_val.is_empty() {
                                row_has_non_empty = true;
                                if cell_col > last_non_empty_c {
                                    last_non_empty_c = cell_col;
                                }
                            }
                            if !display_val.is_empty() || cell_xf > 0 {
                                current_row_cells.push(SparseCell {
                                    col: cell_col,
                                    val: display_val,
                                    raw_num,
                                    xf_idx: cell_xf,
                                });
                            }
                        }
                    }
                    b"row" if !stop_sheet_data => {
                        while sparse_rows.len() <= current_row_idx && sparse_rows.len() < MAX_SCAN_ROWS {
                            sparse_rows.push(Vec::new());
                        }
                        if current_row_idx < sparse_rows.len() {
                            sparse_rows[current_row_idx] = std::mem::take(&mut current_row_cells);
                        }
                        if row_has_non_empty {
                            last_non_empty_r = Some(current_row_idx);
                            empty_streak = 0;
                        } else {
                            empty_streak += 1;
                            if last_non_empty_r.is_some() && empty_streak >= MAX_EMPTY_TAIL {
                                stop_sheet_data = true;
                            }
                        }
                        current_row_idx += 1;
                    }
                    b"sheetData" => stop_sheet_data = true,
                    b"formula" => {
                        in_cf_formula = false;
                        if let Some(ref mut rule) = cur_cf_rule {
                            rule.formulas.push(std::mem::take(&mut formula_buf));
                        }
                    }
                    b"cfRule" => {
                        if let Some(rule) = cur_cf_rule.take() {
                            cf_entries.push(rule);
                        }
                    }
                    b"conditionalFormatting" => cur_cf_bounds.clear(),
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    let Some(last_r) = last_non_empty_r else {
        return (
            ParseExcelResult::err(format!("Worksheet '{active_sheet}' is empty.")),
            0,
            0,
            0,
        );
    };

    let num_r = last_r + 1;
    let num_c = last_non_empty_c + 1;

    let mut grid = vec![vec![String::new(); num_c]; num_r];
    let mut raw_nums = vec![vec![None; num_c]; num_r];
    let mut xf_grid = vec![vec![0usize; num_c]; num_r];

    for (r, cells) in sparse_rows.into_iter().take(num_r).enumerate() {
        for cell in cells {
            if cell.col < num_c {
                grid[r][cell.col] = cell.val;
                raw_nums[r][cell.col] = cell.raw_num;
                xf_grid[r][cell.col] = cell.xf_idx;
            }
        }
    }

    let Some((header_row_idx, header_cols)) = find_header_row(&grid) else {
        return (
            ParseExcelResult::err(
                "Could not find an 'RSE' or 'Region' header column in this sheet.",
            ),
            num_r,
            num_c,
            0,
        );
    };
    let cols_count = header_cols.len();

    let mut style_grid: Vec<Vec<Option<CellStyle>>> = vec![vec![None; num_c]; num_r];
    for r in header_row_idx..num_r {
        if grid[r].iter().all(|v| v.is_empty()) {
            continue;
        }
        for c in 0..num_c {
            style_grid[r][c] = extract_cell_style_from_xf(
                xf_grid[r][c],
                r + 1,
                c + 1,
                raw_nums[r][c],
                &grid[r][c],
                &styles,
                &theme_palette,
                &cf_entries,
            );
        }
    }

    let mut merge_master: HashMap<String, (usize, usize)> = HashMap::new();
    let mut merge_covered: HashSet<String> = HashSet::new();
    for (r1, r2, c1, c2) in merge_ranges {
        if r1 >= num_r || c1 >= num_c {
            continue;
        }
        let bot_r = r2.min(num_r - 1);
        let right_c = c2.min(num_c - 1);
        let top_val = grid[r1][c1].clone();
        let top_style = style_grid[r1][c1].clone();
        let rs = (bot_r - r1) + 1;
        let cs = (right_c - c1) + 1;
        if rs > 1 || cs > 1 {
            merge_master.insert(format!("{r1}:{c1}"), (rs, cs));
        }
        for rr in r1..=bot_r {
            for cc in c1..=right_c {
                if !(rr == r1 && cc == c1) && (rs > 1 || cs > 1) {
                    merge_covered.insert(format!("{rr}:{cc}"));
                }
                if grid[rr][cc].is_empty() && !top_val.is_empty() {
                    grid[rr][cc] = top_val.clone();
                }
                if style_grid[rr][cc].is_none() && top_style.is_some() {
                    style_grid[rr][cc] = top_style.clone();
                }
            }
        }
    }

    let eng = if num_r > COM_MAX_ROWS {
        "Native Rust OOXML (fast mode)"
    } else {
        "Native Rust OOXML"
    };

    let res = build_regions_from_grid(
        &grid,
        &style_grid,
        &merge_master,
        &merge_covered,
        header_row_idx,
        header_cols,
        sheet_names,
        active_sheet,
        eng,
    );
    (res, num_r, num_c, cols_count)
}

pub fn parse_routing_excel_file(file_path: &Path) -> ParseRoutingResult {
    let Ok(file) = File::open(file_path) else {
        return ParseRoutingResult::err("Failed to open routing Excel file.");
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return ParseRoutingResult::err("Invalid routing Excel file (.xlsx/.xlsm expected).");
    };
    let sheets = match parse_workbook_sheets(&mut archive) {
        Ok(s) => s,
        Err(e) => return ParseRoutingResult::err(e),
    };
    let shared_strings = parse_shared_strings(&mut archive);
    let (_, sheet_zip_path) = &sheets[0];

    let Ok(zf) = archive.by_name(sheet_zip_path) else {
        return ParseRoutingResult::err("Could not read first worksheet.");
    };

    let mut reader = Reader::from_reader(BufReader::new(zf));
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cur_row_idx = 0usize;
    let mut last_col: Option<usize> = None;
    let mut in_cell = false;
    let mut cell_col = 0usize;
    let mut cell_type = String::new();
    let mut in_v = false;
    let mut in_is = false;
    let mut in_is_t = false;
    let mut in_is_rph = false;
    let mut val_buf = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"row" => {
                    if let Some(r_str) = attr_val(e, b"r") {
                        if let Ok(r_1) = r_str.parse::<usize>() {
                            cur_row_idx = r_1.saturating_sub(1);
                        }
                    }
                    if cur_row_idx >= 5000 {
                        break;
                    }
                    cur_row.clear();
                    last_col = None;
                }
                b"c" => {
                    in_cell = true;
                    val_buf.clear();
                    in_v = false;
                    in_is = false;
                    in_is_t = false;
                    in_is_rph = false;
                    cell_type = attr_val(e, b"t").unwrap_or_default();
                    cell_col = attr_val(e, b"r")
                        .and_then(|r| parse_cell_ref(&r).map(|(_, c)| c))
                        .unwrap_or_else(|| last_col.map(|c| c + 1).unwrap_or(0));
                    last_col = Some(cell_col);
                }
                b"v" if in_cell => {
                    in_v = true;
                    val_buf.clear();
                }
                b"is" if in_cell => {
                    in_is = true;
                    in_is_rph = false;
                    val_buf.clear();
                }
                b"rPh" if in_cell && in_is => in_is_rph = true,
                b"t" if in_cell && in_is && !in_is_rph => in_is_t = true,
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                b"row" => {
                    if let Some(r_str) = attr_val(e, b"r") {
                        if let Ok(r_1) = r_str.parse::<usize>() {
                            cur_row_idx = r_1.saturating_sub(1);
                        }
                    }
                    cur_row_idx += 1;
                }
                b"c" => {
                    let col = attr_val(e, b"r")
                        .and_then(|r| parse_cell_ref(&r).map(|(_, c)| c))
                        .unwrap_or_else(|| last_col.map(|c| c + 1).unwrap_or(0));
                    last_col = Some(col);
                }
                _ => {}
            }
            Ok(Event::Text(ref e)) if in_cell && (in_v || (in_is && in_is_t && !in_is_rph)) => {
                if let Ok(t) = e.unescape() {
                    val_buf.push_str(&t);
                }
            }
            Ok(Event::CData(ref e)) if in_cell && (in_v || (in_is && in_is_t && !in_is_rph)) => {
                if let Ok(t) = e.decode() {
                    val_buf.push_str(&t);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"v" => in_v = false,
                b"rPh" => in_is_rph = false,
                b"t" => in_is_t = false,
                b"is" => {
                    in_is = false;
                    in_is_rph = false;
                }
                b"c" if in_cell => {
                    in_cell = false;
                    if cell_col < 25 {
                        let s = match cell_type.as_str() {
                            "s" => val_buf
                                .trim()
                                .parse::<usize>()
                                .ok()
                                .and_then(|i| shared_strings.get(i))
                                .map(|s| s.trim().to_string())
                                .unwrap_or_default(),
                            _ => {
                                let t = val_buf.trim();
                                if let Ok(n) = t.parse::<f64>() {
                                    format_cell_val_num(n)
                                } else {
                                    t.to_string()
                                }
                            }
                        };
                        while cur_row.len() <= cell_col {
                            cur_row.push(String::new());
                        }
                        cur_row[cell_col] = s;
                    }
                }
                b"row" => {
                    if cur_row.iter().any(|v| !v.is_empty()) {
                        rows.push(std::mem::take(&mut cur_row));
                    }
                    cur_row_idx += 1;
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    if rows.is_empty() {
        return ParseRoutingResult::err("Routing file is empty.");
    }

    let headers = &rows[0];
    let rse_i = headers
        .iter()
        .position(|h| h.eq_ignore_ascii_case("rse") || h.eq_ignore_ascii_case("region"));
    let Some(rse_i) = rse_i else {
        return ParseRoutingResult::err("Routing Excel must contain an 'RSE' or 'Region' column.");
    };
    let to_i = headers.iter().position(|h| h.eq_ignore_ascii_case("to"));
    let zsi_i = headers
        .iter()
        .position(|h| h.to_ascii_lowercase().contains("zsi"));
    let fix_i = headers
        .iter()
        .position(|h| h.to_ascii_lowercase().contains("fixed"));
    let cc_i = headers.iter().position(|h| h.eq_ignore_ascii_case("cc"));

    let mut parsed: BTreeMap<String, RoutingEntry> = BTreeMap::new();
    for row in &rows[1..] {
        let reg = row.get(rse_i).map(|s| s.trim()).unwrap_or("");
        if reg.is_empty() {
            continue;
        }
        let mut entry = RoutingEntry::default();
        if let Some(ti) = to_i {
            if let Some(v) = row.get(ti).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                entry.to = Some(v.to_string());
            }
        }
        let mut ccs = Vec::new();
        if let Some(zi) = zsi_i {
            if let Some(v) = row.get(zi).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                ccs.push(v.to_string());
            }
        }
        if let Some(fi) = fix_i {
            if let Some(v) = row.get(fi).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                ccs.push(v.to_string());
            }
        }
        if !ccs.is_empty() {
            entry.cc = Some(ccs.join("; "));
        } else if let Some(ci) = cc_i {
            if let Some(v) = row.get(ci).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                entry.cc = Some(v.to_string());
            }
        }
        parsed.insert(reg.to_string(), entry);
    }

    let count = parsed.len();
    ParseRoutingResult {
        ok: true,
        cancelled: None,
        error: None,
        routing: Some(parsed),
        count: Some(count),
    }
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn col_letter(col_0: usize) -> String {
    let mut n = col_0 + 1;
    let mut chars = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        chars.push((b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    chars.into_iter().rev().collect()
}

pub fn write_demo_routing_xlsx(target: &Path) -> Result<(), String> {
    let rows = [
        ["RSE", "To", "CC: ZSI", "Fixed CC"],
        [
            "R4",
            "PSL-(NAL)-Md. Nur-A- Alam",
            "SBM-(ALM)-Mahabub Alam.",
            "PSL-(KNH)-Kazi Nurul Hoque; PSL-(MDR)-Masud Rana khan",
        ],
        [
            "A2",
            "PSL-(MZO)-Md. Zakir Hossain",
            "SBM-(ALM)-Mahabub Alam.",
            "PSL-(KNH)-Kazi Nurul Hoque; PSL-(MDR)-Masud Rana khan",
        ],
        [
            "N4",
            "PSL-(KMO)-Kazi Md. Mostafa",
            "SBM-(RML)-Noor-Ul Azam Khan Romel",
            "PSL-(KNH)-Kazi Nurul Hoque",
        ],
    ];

    let mut sheet_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (r_idx, row) in rows.iter().enumerate() {
        let r_num = r_idx + 1;
        sheet_xml.push_str(&format!(r#"<row r="{r_num}">"#));
        for (c_idx, val) in row.iter().enumerate() {
            let cell_ref = format!("{}{}", col_letter(c_idx), r_num);
            sheet_xml.push_str(&format!(
                r#"<c r="{cell_ref}" t="inlineStr"><is><t>{}</t></is></c>"#,
                xml_escape(val)
            ));
        }
        sheet_xml.push_str("</row>");
    }
    sheet_xml.push_str("</sheetData></worksheet>");

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let workbook_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="RoutingTemplate" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;

    let wb_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#;

    let file = File::create(target).map_err(|e| e.to_string())?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for (name, content) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("xl/workbook.xml", workbook_xml),
        ("xl/_rels/workbook.xml.rels", wb_rels),
        ("xl/worksheets/sheet1.xml", &sheet_xml),
    ] {
        zw.start_file(name, opts).map_err(|e| e.to_string())?;
        zw.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("oea_test_{nanos}_{name}"))
    }

    #[test]
    fn test_color_tint_and_dark_check() {
        assert!(is_dark_hex("#1F4E79"));
        assert!(!is_dark_hex("#FFFFFF"));
        assert_eq!(apply_tint("#000000", 0.5), "#808080");
        assert_eq!(apply_tint("#FFFFFF", -0.5), "#808080");
    }

    #[test]
    fn test_demo_routing_xlsx_roundtrip() {
        let p = temp_path("demo_routing.xlsx");
        write_demo_routing_xlsx(&p).expect("write demo routing");
        let parsed = parse_routing_excel_file(&p);
        let _ = std::fs::remove_file(&p);

        assert!(parsed.ok);
        assert_eq!(parsed.count, Some(3));
        let routing = parsed.routing.unwrap();
        assert_eq!(
            routing.get("R4").and_then(|r| r.to.as_deref()),
            Some("PSL-(NAL)-Md. Nur-A- Alam")
        );
        assert!(routing
            .get("N4")
            .and_then(|r| r.cc.as_deref())
            .unwrap_or("")
            .contains("SBM-(RML)"));
    }

    #[test]
    fn test_xlsx_shared_strings_entities_merges_and_cf() {
        let p = temp_path("table_full.xlsx");
        {
            let file = File::create(&p).unwrap();
            let mut zw = ZipWriter::new(file);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

            let content_types = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

            let root_rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

            let wb_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="Status" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;

            let wb_rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

            let sst_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="4" uniqueCount="4">
  <si><t>RSE</t></si>
  <si><t>ASE</t></si>
  <si><t>A &amp; B</t></si>
  <si><t>Remarks</t></si>
</sst>"#;

            let styles_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="2">
    <font><color rgb="FF000000"/></font>
    <font><b/><color rgb="FFFFFFFF"/></font>
  </fonts>
  <fills count="3">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FF1F4E79"/></patternFill></fill>
  </fills>
  <cellXfs count="2">
    <xf numFmtId="0" fontId="0" fillId="0"/>
    <xf numFmtId="0" fontId="1" fillId="2"><alignment horizontal="center"/></xf>
  </cellXfs>
  <dxfs count="1">
    <dxf><font><b/><color rgb="FF00B050"/></font><fill><patternFill patternType="solid"><bgColor rgb="FFE2EFDA"/></patternFill></fill></dxf>
  </dxfs>
</styleSheet>"#;

            let sheet1_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1">
      <c r="A1" t="s" s="1"><v>0</v></c>
      <c r="B1" t="s" s="1"><v>1</v></c>
      <c r="C1" t="inlineStr" s="1"><is><t>New Shelving</t></is></c>
      <c r="D1" t="s" s="1"><v>3</v></c>
    </row>
    <row r="2">
      <c r="A2" t="inlineStr"><is><t>R4</t></is></c>
      <c r="B2" t="s"><v>2</v></c>
      <c r="C2"><v>5</v></c>
      <c r="D2" t="inlineStr"><is><t>Good</t></is></c>
    </row>
    <row r="3">
      <c r="B3" t="inlineStr"><is><t>R410</t></is></c>
      <c r="C3"><v>0</v></c>
      <c r="D3" t="inlineStr"><is><t>0 steps taken</t></is></c>
    </row>
    <row r="4">
      <c r="A4" t="inlineStr"><is><t>R4 Total</t></is></c>
      <c r="C4"><v>5</v></c>
    </row>
  </sheetData>
  <mergeCells count="1"><mergeCell ref="A2:A3"/></mergeCells>
  <conditionalFormatting sqref="C2:C3">
    <cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan"><formula>0</formula></cfRule>
  </conditionalFormatting>
</worksheet>"#;

            for (name, data) in [
                ("[Content_Types].xml", content_types),
                ("_rels/.rels", root_rels),
                ("xl/workbook.xml", wb_xml),
                ("xl/_rels/workbook.xml.rels", wb_rels),
                ("xl/sharedStrings.xml", sst_xml),
                ("xl/styles.xml", styles_xml),
                ("xl/worksheets/sheet1.xml", sheet1_xml),
            ] {
                zw.start_file(name, opts).unwrap();
                zw.write_all(data.as_bytes()).unwrap();
            }
            zw.finish().unwrap();
        }

        let cancel = AtomicBool::new(false);
        let (res, num_r, num_c, _) = parse_xlsx_fast(&p, None, &cancel);
        let _ = std::fs::remove_file(&p);

        assert!(res.ok);
        assert_eq!(num_r, 4);
        assert_eq!(num_c, 4);
        let td = res.table_data.unwrap();
        let r4_rows = td.get("R4").unwrap();
        assert_eq!(r4_rows.len(), 2);
        assert_eq!(r4_rows[0].get("ASE").and_then(|v| v.as_str()), Some("A & B"));
        assert_eq!(r4_rows[1].get("isRedRow").and_then(|v| v.as_bool()), Some(true));
        // CF rule should apply green/bold to C2 (val=5 > 0)
        assert!(r4_rows[0].contains_key("_s"));
        let palette = res.style_palette.unwrap();
        let sid = r4_rows[0]
            .get("_s")
            .and_then(|v| v.get("New Shelving"))
            .and_then(|v| v.as_u64())
            .unwrap() as usize;
        assert_eq!(palette[sid].bg.as_deref(), Some("#E2EFDA"));
        assert_eq!(palette[sid].color.as_deref(), Some("#00B050"));
    }

    #[test]
    fn test_format_num_and_case_insensitive_remarks() {
        assert_eq!(format_cell_val_num(-0.0), "0");
        assert_eq!(format_cell_val_num(0.1 + 0.2), "0.3");
        assert_eq!(format_cell_val_num(14.0), "14");

        let headers = vec![
            HeaderCol { name: "rse".to_string(), idx: 0 },
            HeaderCol { name: "remarks".to_string(), idx: 1 },
        ];
        let grid = vec![
            vec!["rse".to_string(), "remarks".to_string()],
            vec!["R4".to_string(), "Immediate Attention Needed".to_string()],
        ];
        let styles = vec![vec![None; 2]; 2];
        let res = build_regions_from_grid(
            &grid,
            &styles,
            &HashMap::new(),
            &HashSet::new(),
            0,
            headers,
            vec!["Sheet1".to_string()],
            "Sheet1".to_string(),
            "test",
        );
        assert!(res.ok);
        let td = res.table_data.unwrap();
        let row = &td["R4"][0];
        assert_eq!(row.get("isRedRow").and_then(|v| v.as_bool()), Some(true));
    }

    #[test]
    fn test_parse_cell_ref_overflow_and_rph_ignored() {
        assert_eq!(parse_cell_ref("A1"), Some((0, 0)));
        assert_eq!(parse_cell_ref("$B$10"), Some((9, 1)));
        assert_eq!(parse_cell_ref("AAAAAAAAAAAAAAAAAAAA1"), None);
        assert_eq!(parse_cell_ref("A99999999999999999999999"), None);
        assert_eq!(
            normalize_zip_rel(Some("xl"), "../xl/worksheets/sheet1.xml"),
            "xl/worksheets/sheet1.xml"
        );
        assert_eq!(
            normalize_zip_rel(Some("xl"), "worksheets\\sheet2.xml"),
            "xl/worksheets/sheet2.xml"
        );

        let p = temp_path("rph_shared_strings.zip");
        {
            let file = File::create(&p).unwrap();
            let mut zw = ZipWriter::new(file);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("xl/sharedStrings.xml", opts).unwrap();
            zw.write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <si><t>Tokyo</t><rPh sb="0" eb="2"><t>RUBY</t></rPh></si>
</sst>"#,
            )
            .unwrap();
            zw.finish().unwrap();
        }
        let mut archive = ZipArchive::new(File::open(&p).unwrap()).unwrap();
        let sst = parse_shared_strings(&mut archive);
        let _ = std::fs::remove_file(&p);
        assert_eq!(sst, vec!["Tokyo".to_string()]);
    }
}
