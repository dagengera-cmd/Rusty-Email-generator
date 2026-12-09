#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod excel;
mod models;
mod storage;
mod ui;
mod win_com;

use crate::models::{OutlookDraft, ParseExcelResult, ParseRoutingResult, ZipItem};
use rfd::FileDialog;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[derive(Debug, Deserialize)]
struct IpcEnvelope {
    id: u64,
    cmd: String,
    #[serde(default)]
    args: Value,
}

enum DialogKind {
    PickExcel { use_excel_com: bool },
    PickRouting,
    SaveDemoRouting,
    SaveText { default_name: String, content: String },
    SaveBatchZip { default_name: String, items: Vec<ZipItem> },
}

struct DialogRequest {
    id: u64,
    kind: DialogKind,
}

enum UserEvent {
    EvalJs(String),
    ShowDialog(DialogRequest),
}

struct SharedAppState {
    current_excel_path: Mutex<Option<PathBuf>>,
    active_cancel: Mutex<Option<Arc<AtomicBool>>>,
    parse_gen: AtomicU64,
}

impl SharedAppState {
    fn begin_parse(&self) -> (u64, Arc<AtomicBool>) {
        let seq = self.parse_gen.fetch_add(1, Ordering::Relaxed) + 1;
        if let Ok(mut guard) = self.active_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.store(true, Ordering::Relaxed);
            }
            let fresh = Arc::new(AtomicBool::new(false));
            *guard = Some(fresh.clone());
            return (seq, fresh);
        }
        (seq, Arc::new(AtomicBool::new(false)))
    }

    fn cancel_active_parse(&self) {
        self.parse_gen.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.active_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.store(true, Ordering::Relaxed);
            }
        }
    }
}

fn eval_resolve(proxy: &EventLoopProxy<UserEvent>, id: u64, payload: Value) {
    let mut json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_string());
    if json_str.contains('\u{2028}') || json_str.contains('\u{2029}') {
        json_str = json_str
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
    }
    let script = format!("window.__resolveIpc({id}, {json_str});");
    let _ = proxy.send_event(UserEvent::EvalJs(script));
}

fn eval_reject(proxy: &EventLoopProxy<UserEvent>, id: u64, msg: &str) {
    let mut quoted = serde_json::to_string(msg).unwrap_or_else(|_| "\"IPC error\"".to_string());
    if quoted.contains('\u{2028}') || quoted.contains('\u{2029}') {
        quoted = quoted
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
    }
    let script = format!("window.__rejectIpc({id}, {quoted});");
    let _ = proxy.send_event(UserEvent::EvalJs(script));
}

fn parse_excel_smart(
    file_path: &Path,
    requested_sheet: Option<&str>,
    use_excel_com: bool,
    cancel_flag: &AtomicBool,
) -> ParseExcelResult {
    let ext = file_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut res = if ext == "xls" {
        win_com::parse_excel_com_displayformat(file_path, requested_sheet, None, None, cancel_flag)
            .unwrap_or_else(|| {
                ParseExcelResult::err(
                    "Could not read legacy .xls file (Excel COM timed out or is unavailable). Save as .xlsx and try again.",
                )
            })
    } else {
        let (fast_res, num_r, num_c, cols_count) =
            excel::parse_xlsx_fast(file_path, requested_sheet, cancel_flag);
        if !fast_res.ok {
            fast_res
        } else if use_excel_com
            && num_r > 0
            && num_r <= excel::COM_MAX_ROWS
            && num_r * cols_count.max(1) <= excel::COM_MAX_CELLS
            && !cancel_flag.load(Ordering::Relaxed)
        {
            win_com::parse_excel_com_displayformat(
                file_path,
                requested_sheet,
                Some(num_r),
                Some(num_c),
                cancel_flag,
            )
            .filter(|r| r.ok)
            .unwrap_or(fast_res)
        } else {
            fast_res
        }
    };

    res.file_name = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string());
    res
}

fn handle_ipc_message(
    raw_body: &str,
    state: &Arc<SharedAppState>,
    proxy: &EventLoopProxy<UserEvent>,
) {
    let Ok(env) = serde_json::from_str::<IpcEnvelope>(raw_body) else {
        return;
    };
    let id = env.id;

    match env.cmd.as_str() {
        "load_profile" => {
            let p = proxy.clone();
            std::thread::spawn(move || {
                let data = storage::load_profile();
                eval_resolve(&p, id, json!({ "data": data }));
            });
        }
        "save_profile" => {
            let json_str = env
                .args
                .get("json")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let p = proxy.clone();
            std::thread::spawn(move || match storage::save_profile(&json_str) {
                Ok(()) => eval_resolve(&p, id, Value::Bool(true)),
                Err(e) => eval_reject(&p, id, &e),
            });
        }
        "pick_and_parse_excel" => {
            let use_excel_com = env
                .args
                .get("useExcelCom")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let _ = proxy.send_event(UserEvent::ShowDialog(DialogRequest {
                id,
                kind: DialogKind::PickExcel { use_excel_com },
            }));
        }
        "parse_current_sheet" => {
            let sheet_name = env
                .args
                .get("sheetName")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());
            let use_excel_com = env
                .args
                .get("useExcelCom")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let st = state.clone();
            let p = proxy.clone();
            std::thread::spawn(move || {
                let path_opt = st.current_excel_path.lock().ok().and_then(|g| g.clone());
                let Some(path) = path_opt else {
                    let res = ParseExcelResult::err("Please select an Excel file first.");
                    eval_resolve(&p, id, serde_json::to_value(res).unwrap_or(Value::Null));
                    return;
                };
                if !path.exists() {
                    let res = ParseExcelResult::err("Selected Excel file no longer exists.");
                    eval_resolve(&p, id, serde_json::to_value(res).unwrap_or(Value::Null));
                    return;
                }
                let (my_gen, my_cancel) = st.begin_parse();
                let res = parse_excel_smart(&path, sheet_name.as_deref(), use_excel_com, &my_cancel);
                let out = if st.parse_gen.load(Ordering::Relaxed) != my_gen {
                    ParseExcelResult::cancelled()
                } else {
                    res
                };
                eval_resolve(&p, id, serde_json::to_value(out).unwrap_or(Value::Null));
            });
        }
        "pick_and_parse_routing" => {
            let _ = proxy.send_event(UserEvent::ShowDialog(DialogRequest {
                id,
                kind: DialogKind::PickRouting,
            }));
        }
        "save_demo_routing" => {
            let _ = proxy.send_event(UserEvent::ShowDialog(DialogRequest {
                id,
                kind: DialogKind::SaveDemoRouting,
            }));
        }
        "save_text_file" => {
            let default_name = env
                .args
                .get("defaultName")
                .and_then(|v| v.as_str())
                .unwrap_or("email.eml")
                .to_string();
            let content = env
                .args
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let _ = proxy.send_event(UserEvent::ShowDialog(DialogRequest {
                id,
                kind: DialogKind::SaveText {
                    default_name,
                    content,
                },
            }));
        }
        "save_batch_zip" => {
            let default_name = env
                .args
                .get("defaultName")
                .and_then(|v| v.as_str())
                .unwrap_or("Batch_Emails.zip")
                .to_string();
            let items: Vec<ZipItem> = env
                .args
                .get("items")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let _ = proxy.send_event(UserEvent::ShowDialog(DialogRequest {
                id,
                kind: DialogKind::SaveBatchZip {
                    default_name,
                    items,
                },
            }));
        }
        "open_outlook_draft" => {
            let to = env.args.get("to").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cc = env.args.get("cc").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let subject = env.args.get("subject").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let html = env.args.get("html").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let p = proxy.clone();
            std::thread::spawn(move || {
                let res = win_com::open_outlook_draft(&to, &cc, &subject, &html);
                eval_resolve(&p, id, Value::String(res));
            });
        }
        "batch_outlook_drafts" => {
            let drafts: Vec<OutlookDraft> = env
                .args
                .get("drafts")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let p = proxy.clone();
            std::thread::spawn(move || {
                let res = win_com::batch_outlook_drafts(&drafts);
                eval_resolve(&p, id, Value::String(res));
            });
        }
        other => {
            eval_reject(proxy, id, &format!("Unknown command: {other}"));
        }
    }
}

fn handle_dialog_request(
    req: DialogRequest,
    window: &tao::window::Window,
    state: &Arc<SharedAppState>,
    proxy: &EventLoopProxy<UserEvent>,
) {
    let id = req.id;
    match req.kind {
        DialogKind::PickExcel { use_excel_com } => {
            let picked = FileDialog::new()
                .set_title("Choose Excel File")
                .set_parent(window)
                .add_filter("Excel Files", &["xlsx", "xlsm", "xls"])
                .add_filter("All files", &["*"])
                .pick_file();
            let Some(path) = picked else {
                let res = ParseExcelResult::cancelled();
                eval_resolve(proxy, id, serde_json::to_value(res).unwrap_or(Value::Null));
                return;
            };
            if let Ok(mut guard) = state.current_excel_path.lock() {
                *guard = Some(path.clone());
            }
            let st = state.clone();
            let p = proxy.clone();
            std::thread::spawn(move || {
                let (my_gen, my_cancel) = st.begin_parse();
                let res = parse_excel_smart(&path, None, use_excel_com, &my_cancel);
                let out = if st.parse_gen.load(Ordering::Relaxed) != my_gen {
                    ParseExcelResult::cancelled()
                } else {
                    res
                };
                eval_resolve(&p, id, serde_json::to_value(out).unwrap_or(Value::Null));
            });
        }
        DialogKind::PickRouting => {
            let picked = FileDialog::new()
                .set_title("Choose Routing Excel File")
                .set_parent(window)
                .add_filter("Excel Files", &["xlsx", "xlsm"])
                .add_filter("All files", &["*"])
                .pick_file();
            let Some(path) = picked else {
                let res = ParseRoutingResult::cancelled();
                eval_resolve(proxy, id, serde_json::to_value(res).unwrap_or(Value::Null));
                return;
            };
            let p = proxy.clone();
            std::thread::spawn(move || {
                let res = excel::parse_routing_excel_file(&path);
                eval_resolve(&p, id, serde_json::to_value(res).unwrap_or(Value::Null));
            });
        }
        DialogKind::SaveDemoRouting => {
            let saved = FileDialog::new()
                .set_title("Save Demo Routing Template")
                .set_parent(window)
                .set_file_name("Demo_Routing_Template.xlsx")
                .add_filter("Excel Workbook", &["xlsx"])
                .save_file();
            let Some(path) = saved else {
                eval_resolve(proxy, id, Value::Bool(false));
                return;
            };
            let p = proxy.clone();
            std::thread::spawn(move || match excel::write_demo_routing_xlsx(&path) {
                Ok(()) => eval_resolve(&p, id, Value::Bool(true)),
                Err(e) => eval_reject(&p, id, &e),
            });
        }
        DialogKind::SaveText {
            default_name,
            content,
        } => {
            let saved = FileDialog::new()
                .set_title("Save Email Draft (.EML)")
                .set_parent(window)
                .set_file_name(&default_name)
                .add_filter("Email File", &["eml"])
                .save_file();
            let Some(path) = saved else {
                eval_resolve(proxy, id, Value::Bool(false));
                return;
            };
            let p = proxy.clone();
            std::thread::spawn(move || match storage::save_text_file(&path, &content) {
                Ok(()) => eval_resolve(&p, id, Value::Bool(true)),
                Err(e) => eval_reject(&p, id, &e),
            });
        }
        DialogKind::SaveBatchZip {
            default_name,
            items,
        } => {
            let saved = FileDialog::new()
                .set_title("Save Batch ZIP")
                .set_parent(window)
                .set_file_name(&default_name)
                .add_filter("ZIP Archive", &["zip"])
                .save_file();
            let Some(path) = saved else {
                eval_resolve(proxy, id, json!({ "ok": false, "cancelled": true }));
                return;
            };
            let p = proxy.clone();
            std::thread::spawn(move || match storage::save_batch_zip(&path, &items) {
                Ok(count) => eval_resolve(&p, id, json!({ "ok": true, "count": count })),
                Err(e) => eval_reject(&p, id, &e),
            });
        }
    }
}

fn main() {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Outlook Email Automator - Windows Desktop Edition")
        .with_inner_size(LogicalSize::new(1380.0, 880.0))
        .with_min_inner_size(LogicalSize::new(1024.0, 680.0))
        .build(&event_loop)
        .expect("Failed to create desktop window");

    let state = Arc::new(SharedAppState {
        current_excel_path: Mutex::new(None),
        active_cancel: Mutex::new(None),
        parse_gen: AtomicU64::new(0),
    });

    let ipc_state = state.clone();
    let ipc_proxy = proxy.clone();

    let webview = WebViewBuilder::new()
        .with_html(ui::HTML_UI)
        .with_ipc_handler(move |req| {
            handle_ipc_message(req.body(), &ipc_state, &ipc_proxy);
        })
        .build(&window)
        .expect("Failed to create WebView2 window");

    let loop_state = state.clone();
    let loop_proxy = proxy.clone();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                loop_state.cancel_active_parse();
                win_com::kill_all_active_excel();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::EvalJs(script)) => {
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::ShowDialog(req)) => {
                handle_dialog_request(req, &window, &loop_state, &loop_proxy);
            }
            _ => {}
        }
    });
}
