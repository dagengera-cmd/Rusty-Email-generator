use crate::models::{CellStyle, OutlookDraft, ParseExcelResult};
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::excel::{
        build_regions_from_grid, col_letter, excel_col_width_to_px, find_header_row,
        format_cell_val_num, format_excel_serial_date, format_pt, GridExtras, COM_MAX_CELLS,
        COM_MAX_ROWS, MAX_SCAN_COLS,
    };
    use std::collections::{HashMap, HashSet};
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed, ManuallyDrop};
    use std::ops::Deref;
    use std::sync::atomic::Ordering;
    use std::sync::{mpsc, Mutex, OnceLock};
    use std::time::Duration;
    use windows::core::{BSTR, GUID, IUnknown, Interface, PCWSTR, VARIANT};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
    use windows::Win32::System::Com::{
        CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch,
        CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, DISPATCH_FLAGS,
        DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, SAFEARRAY,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::System::Ole::{SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound};
    use windows::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };
    use windows::Win32::System::Variant::{
        VariantClear, VT_ARRAY, VT_BOOL, VT_BSTR, VT_DATE, VT_DISPATCH, VT_EMPTY, VT_I2, VT_I4,
        VT_I8, VT_NULL, VT_R4, VT_R8, VT_UI2, VT_UI4, VT_UNKNOWN,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

    const LOCALE_USER_DEFAULT: u32 = 0x0400;
    const DISPID_PROPERTYPUT: i32 = -3;
    const COM_TIMEOUT_SECS: u64 = 30;
    const VT_CY_U16: u16 = 6;
    const VT_ERROR_U16: u16 = 10;

    static OUTLOOK_LOCK: Mutex<()> = Mutex::new(());
    static EXCEL_LOCK: Mutex<()> = Mutex::new(());
    static ACTIVE_EXCEL_PIDS: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    static EXCEL_JOB: OnceLock<Option<isize>> = OnceLock::new();

    fn pids_mutex() -> &'static Mutex<HashSet<u32>> {
        ACTIVE_EXCEL_PIDS.get_or_init(|| Mutex::new(HashSet::new()))
    }

    fn get_or_create_excel_job() -> Option<HANDLE> {
        let raw = *EXCEL_JOB.get_or_init(|| unsafe {
            let Ok(h_job) = CreateJobObjectW(None, PCWSTR::null()) else {
                return None;
            };
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                h_job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .is_err()
            {
                let _ = CloseHandle(h_job);
                return None;
            }
            Some(h_job.0 as isize)
        });
        raw.map(|v| HANDLE(v as *mut c_void))
    }

    fn register_excel_hwnd(hwnd_val: i64) -> Option<u32> {
        if hwnd_val == 0 {
            return None;
        }
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(HWND(hwnd_val as isize as *mut c_void), Some(&mut pid));
        }
        if pid == 0 {
            return None;
        }
        if let Ok(mut set) = pids_mutex().lock() {
            set.insert(pid);
        }
        if let Some(h_job) = get_or_create_excel_job() {
            unsafe {
                if let Ok(h_proc) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid) {
                    let _ = AssignProcessToJobObject(h_job, h_proc);
                    let _ = CloseHandle(h_proc);
                }
            }
        }
        Some(pid)
    }

    fn unregister_excel_pid(pid: Option<u32>) {
        if let Some(p) = pid {
            if let Ok(mut set) = pids_mutex().lock() {
                set.remove(&p);
            }
        }
    }

    fn terminate_pid(pid: u32) {
        if pid == 0 {
            return;
        }
        unsafe {
            if let Ok(h_proc) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(h_proc, 1);
                let _ = CloseHandle(h_proc);
            }
        }
        unregister_excel_pid(Some(pid));
    }

    pub fn kill_all_active_excel() {
        let pids: Vec<u32> = match pids_mutex().lock() {
            Ok(set) => set.iter().copied().collect(),
            Err(_) => Vec::new(),
        };
        for pid in pids {
            terminate_pid(pid);
        }
    }

    struct CoGuard(bool);
    impl CoGuard {
        fn init_sta() -> Self {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                Self(hr.is_ok())
            }
        }
    }
    impl Drop for CoGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    fn create_dispatch(prog_id: &str, local_server_only: bool) -> windows::core::Result<IDispatch> {
        let wide: Vec<u16> = prog_id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let clsid = CLSIDFromProgID(PCWSTR::from_raw(wide.as_ptr()))?;
            let ctx = if local_server_only {
                CLSCTX_LOCAL_SERVER
            } else {
                CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER
            };
            CoCreateInstance(&clsid, None, ctx)
        }
    }

    fn disp_id(disp: &IDispatch, name: &str) -> windows::core::Result<i32> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let ptr = PCWSTR::from_raw(wide.as_ptr());
        let mut id = 0i32;
        unsafe {
            disp.GetIDsOfNames(&GUID::zeroed(), &ptr, 1, LOCALE_USER_DEFAULT, &mut id)?;
        }
        Ok(id)
    }

    /// RAII guard that ensures `VariantClear` runs on a `VARIANT` when dropped
    /// (windows-rs 0.58+ no longer clears `VARIANT` automatically on drop).
    struct OwnedVar(VARIANT);

    impl Deref for OwnedVar {
        type Target = VARIANT;
        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for OwnedVar {
        fn drop(&mut self) {
            unsafe {
                let _ = VariantClear(&mut self.0);
            }
        }
    }

    struct VarVecGuard(Vec<VARIANT>);

    impl Drop for VarVecGuard {
        fn drop(&mut self) {
            for v in &mut self.0 {
                unsafe {
                    let _ = VariantClear(v);
                }
            }
        }
    }

    fn disp_get(disp: &IDispatch, name: &str, args_forward: Vec<VARIANT>) -> windows::core::Result<OwnedVar> {
        let mut args = VarVecGuard(args_forward.into_iter().rev().collect());
        let id = disp_id(disp, name)?;
        let dp = DISPPARAMS {
            rgvarg: if args.0.is_empty() {
                std::ptr::null_mut()
            } else {
                args.0.as_mut_ptr()
            },
            rgdispidNamedArgs: std::ptr::null_mut(),
            cArgs: args.0.len() as u32,
            cNamedArgs: 0,
        };
        let mut res = OwnedVar(VARIANT::default());
        unsafe {
            disp.Invoke(
                id,
                &GUID::zeroed(),
                LOCALE_USER_DEFAULT,
                DISPATCH_FLAGS(DISPATCH_PROPERTYGET.0 | DISPATCH_METHOD.0),
                &dp,
                Some(&mut res.0),
                None,
                None,
            )?;
        }
        Ok(res)
    }

    fn disp_call(disp: &IDispatch, name: &str, args_forward: Vec<VARIANT>) -> windows::core::Result<OwnedVar> {
        let mut args = VarVecGuard(args_forward.into_iter().rev().collect());
        let id = disp_id(disp, name)?;
        let dp = DISPPARAMS {
            rgvarg: if args.0.is_empty() {
                std::ptr::null_mut()
            } else {
                args.0.as_mut_ptr()
            },
            rgdispidNamedArgs: std::ptr::null_mut(),
            cArgs: args.0.len() as u32,
            cNamedArgs: 0,
        };
        let mut res = OwnedVar(VARIANT::default());
        unsafe {
            disp.Invoke(
                id,
                &GUID::zeroed(),
                LOCALE_USER_DEFAULT,
                DISPATCH_METHOD,
                &dp,
                Some(&mut res.0),
                None,
                None,
            )?;
        }
        Ok(res)
    }

    fn disp_put(disp: &IDispatch, name: &str, val: VARIANT) -> windows::core::Result<()> {
        let mut val_guard = OwnedVar(val);
        let id = disp_id(disp, name)?;
        let mut put_dispid = DISPID_PROPERTYPUT;
        let dp = DISPPARAMS {
            rgvarg: &mut val_guard.0,
            rgdispidNamedArgs: &mut put_dispid,
            cArgs: 1,
            cNamedArgs: 1,
        };
        unsafe {
            disp.Invoke(
                id,
                &GUID::zeroed(),
                LOCALE_USER_DEFAULT,
                DISPATCH_PROPERTYPUT,
                &dp,
                None,
                None,
                None,
            )?;
        }
        Ok(())
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    union RawVariantVal {
        l_val: i32,
        i_val: i16,
        ll_val: i64,
        ul_val: u32,
        ui_val: u16,
        dbl_val: f64,
        flt_val: f32,
        bool_val: i16,
        bstr_val: *mut u16,
        pdisp: *mut c_void,
        parray: *mut SAFEARRAY,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct RawVariant {
        vt: u16,
        _r1: u16,
        _r2: u16,
        _r3: u16,
        val: RawVariantVal,
    }

    const _: () = assert!(size_of::<VARIANT>() >= size_of::<RawVariant>());
    const _: () = assert!(size_of::<BSTR>() == size_of::<*mut u16>());

    #[inline]
    fn raw_var(v: &VARIANT) -> RawVariant {
        unsafe { std::ptr::read(v as *const VARIANT as *const RawVariant) }
    }

    #[inline]
    fn make_var(raw: RawVariant) -> VARIANT {
        let mut out = VARIANT::default();
        unsafe {
            std::ptr::write(&mut out as *mut VARIANT as *mut RawVariant, raw);
        }
        out
    }

    fn var_i32(v: i32) -> VARIANT {
        make_var(RawVariant {
            vt: VT_I4.0,
            _r1: 0,
            _r2: 0,
            _r3: 0,
            val: RawVariantVal { l_val: v },
        })
    }

    fn var_bool(b: bool) -> VARIANT {
        make_var(RawVariant {
            vt: VT_BOOL.0,
            _r1: 0,
            _r2: 0,
            _r3: 0,
            val: RawVariantVal {
                bool_val: if b { -1 } else { 0 },
            },
        })
    }

    fn var_str(s: &str) -> VARIANT {
        let bstr = ManuallyDrop::new(BSTR::from(s));
        let ptr = unsafe { std::ptr::read(&*bstr as *const BSTR as *const *mut u16) };
        make_var(RawVariant {
            vt: VT_BSTR.0,
            _r1: 0,
            _r2: 0,
            _r3: 0,
            val: RawVariantVal { bstr_val: ptr },
        })
    }

    fn var_to_disp(v: &VARIANT) -> windows::core::Result<IDispatch> {
        let rv = raw_var(v);
        unsafe {
            if rv.vt == VT_DISPATCH.0 {
                if let Some(disp) = IDispatch::from_raw_borrowed(&rv.val.pdisp) {
                    return Ok(disp.clone());
                }
            } else if rv.vt == VT_UNKNOWN.0 {
                if let Some(unk) = IUnknown::from_raw_borrowed(&rv.val.pdisp) {
                    return unk.cast::<IDispatch>();
                }
            }
        }
        Err(windows::core::Error::empty())
    }

    fn var_to_i64(v: &VARIANT) -> Option<i64> {
        let rv = raw_var(v);
        let vt = rv.vt;
        unsafe {
            if vt == VT_I4.0 {
                Some(rv.val.l_val as i64)
            } else if vt == VT_I2.0 {
                Some(rv.val.i_val as i64)
            } else if vt == VT_I8.0 {
                Some(rv.val.ll_val)
            } else if vt == VT_UI4.0 {
                Some(rv.val.ul_val as i64)
            } else if vt == VT_UI2.0 {
                Some(rv.val.ui_val as i64)
            } else if vt == VT_R8.0 {
                Some(rv.val.dbl_val.round() as i64)
            } else if vt == VT_R4.0 {
                Some((rv.val.flt_val as f64).round() as i64)
            } else {
                None
            }
        }
    }

    fn var_to_f64(v: &VARIANT) -> Option<f64> {
        let rv = raw_var(v);
        let vt = rv.vt;
        unsafe {
            if vt == VT_R8.0 {
                Some(rv.val.dbl_val)
            } else if vt == VT_R4.0 {
                Some(rv.val.flt_val as f64)
            } else if vt == VT_I4.0 {
                Some(rv.val.l_val as f64)
            } else if vt == VT_I2.0 {
                Some(rv.val.i_val as f64)
            } else if vt == VT_I8.0 {
                Some(rv.val.ll_val as f64)
            } else if vt == VT_UI4.0 {
                Some(rv.val.ul_val as f64)
            } else if vt == VT_UI2.0 {
                Some(rv.val.ui_val as f64)
            } else {
                None
            }
        }
    }

    fn var_to_bool(v: &VARIANT) -> bool {
        let rv = raw_var(v);
        let vt = rv.vt;
        unsafe {
            if vt == VT_BOOL.0 {
                rv.val.bool_val != 0
            } else if vt == VT_I4.0 {
                rv.val.l_val != 0
            } else {
                false
            }
        }
    }

    fn var_to_cell_str(v: &VARIANT) -> String {
        let rv = raw_var(v);
        let vt = rv.vt;
        if vt == VT_EMPTY.0 || vt == VT_NULL.0 {
            return String::new();
        }
        if vt == VT_BSTR.0 {
            let ptr = unsafe { rv.val.bstr_val };
            if ptr.is_null() {
                return String::new();
            }
            // Win32 BSTR stores byte length in the 4-byte prefix immediately preceding ptr.
            let byte_len = unsafe { *(ptr as *const u32).offset(-1) } as usize;
            let slice = unsafe { std::slice::from_raw_parts(ptr as *const u16, byte_len / 2) };
            return String::from_utf16_lossy(slice).trim().to_string();
        }
        unsafe {
            if vt == VT_I4.0 {
                return rv.val.l_val.to_string();
            }
            if vt == VT_I2.0 {
                return rv.val.i_val.to_string();
            }
            if vt == VT_I8.0 {
                return rv.val.ll_val.to_string();
            }
            if vt == VT_UI4.0 {
                return rv.val.ul_val.to_string();
            }
            if vt == VT_UI2.0 {
                return rv.val.ui_val.to_string();
            }
            if vt == VT_R8.0 {
                return format_cell_val_num(rv.val.dbl_val);
            }
            if vt == VT_R4.0 {
                return format_cell_val_num(rv.val.flt_val as f64);
            }
            if vt == VT_CY_U16 {
                return format_cell_val_num(rv.val.ll_val as f64 / 10_000.0);
            }
            if vt == VT_ERROR_U16 {
                return match rv.val.ul_val {
                    0x800A07D0 => "#NULL!".to_string(),
                    0x800A07D7 => "#DIV/0!".to_string(),
                    0x800A07DF => "#VALUE!".to_string(),
                    0x800A07E7 => "#REF!".to_string(),
                    0x800A07ED => "#NAME?".to_string(),
                    0x800A07F4 => "#NUM!".to_string(),
                    0x800A07FA => "#N/A".to_string(),
                    _ => String::new(),
                };
            }
            if vt == VT_DATE.0 {
                let d = rv.val.dbl_val;
                return format_excel_serial_date(d).unwrap_or_else(|| format_cell_val_num(d));
            }
            if vt == VT_BOOL.0 {
                return if rv.val.bool_val != 0 {
                    "TRUE".to_string()
                } else {
                    "FALSE".to_string()
                };
            }
        }
        String::new()
    }

    fn bgr_int_to_hex(ci: i64) -> Option<String> {
        if ci < 0 {
            return None;
        }
        let u = ci as u32;
        let r = u & 0xFF;
        let g = (u >> 8) & 0xFF;
        let b = (u >> 16) & 0xFF;
        Some(format!("#{r:02X}{g:02X}{b:02X}"))
    }

    fn read_com_border_css(borders: &IDispatch, edge_id: i32) -> Option<String> {
        let b_var = disp_get(borders, "Item", vec![var_i32(edge_id)]).ok()?;
        let b = var_to_disp(&b_var).ok()?;
        let line_style = disp_get(&b, "LineStyle", Vec::new())
            .ok()
            .and_then(|v| var_to_i64(&v))
            .unwrap_or(-4142);
        if line_style == -4142 || line_style == 0 {
            return None;
        }
        let weight = disp_get(&b, "Weight", Vec::new())
            .ok()
            .and_then(|v| var_to_i64(&v))
            .unwrap_or(2);
        let kind = match line_style {
            -4119 => "double",
            -4118 => "dotted",
            -4115 | 4 | 5 => "dashed",
            _ => "solid",
        };
        let width = if kind == "double" {
            "3px"
        } else {
            match weight {
                -4138 => "2px",
                4 => "3px",
                _ => "1px",
            }
        };
        let color = disp_get(&b, "Color", Vec::new())
            .ok()
            .and_then(|v| var_to_i64(&v))
            .and_then(bgr_int_to_hex)
            .unwrap_or_else(|| "#000000".to_string());
        Some(format!("{width} {kind} {color}"))
    }

    pub fn open_outlook_draft(to_addr: &str, cc_addr: &str, subject: &str, html_body: &str) -> String {
        let _guard = match OUTLOOK_LOCK.lock() {
            Ok(g) => g,
            Err(_) => return "Outlook COM lock poisoned.".to_string(),
        };
        let _co = CoGuard::init_sta();
        let outlook = match create_dispatch("Outlook.Application", false) {
            Ok(o) => o,
            Err(e) => return format!("Outlook error: {e}"),
        };
        let mail_var = match disp_call(&outlook, "CreateItem", vec![var_i32(0)]) {
            Ok(v) => v,
            Err(e) => return format!("Outlook error: {e}"),
        };
        let mail = match var_to_disp(&mail_var) {
            Ok(m) => m,
            Err(e) => return format!("Outlook error: {e}"),
        };
        let res = (|| -> windows::core::Result<()> {
            disp_put(&mail, "To", var_str(to_addr))?;
            disp_put(&mail, "CC", var_str(cc_addr))?;
            disp_put(&mail, "Subject", var_str(subject))?;
            disp_put(&mail, "HTMLBody", var_str(html_body))?;
            disp_call(&mail, "Display", vec![var_bool(false)])?;
            Ok(())
        })();
        match res {
            Ok(()) => "OK".to_string(),
            Err(e) => format!("Outlook error: {e}"),
        }
    }

    pub fn batch_outlook_drafts(drafts: &[OutlookDraft]) -> String {
        let _guard = match OUTLOOK_LOCK.lock() {
            Ok(g) => g,
            Err(_) => return "Outlook COM lock poisoned.".to_string(),
        };
        let _co = CoGuard::init_sta();
        let outlook = match create_dispatch("Outlook.Application", false) {
            Ok(o) => o,
            Err(e) => return format!("Outlook batch error: {e}"),
        };
        let mut count = 0usize;
        for d in drafts {
            let res = (|| -> windows::core::Result<()> {
                let mail_var = disp_call(&outlook, "CreateItem", vec![var_i32(0)])?;
                let mail = var_to_disp(&mail_var)?;
                disp_put(&mail, "To", var_str(d.to.as_str()))?;
                disp_put(&mail, "CC", var_str(d.cc.as_str()))?;
                disp_put(&mail, "Subject", var_str(d.subject.as_str()))?;
                disp_put(&mail, "HTMLBody", var_str(d.html.as_str()))?;
                disp_call(&mail, "Display", vec![var_bool(false)])?;
                Ok(())
            })();
            if let Err(e) = res {
                return format!("Outlook batch error: {e}");
            }
            count += 1;
        }
        format!("OK:Opened {count} email drafts in Microsoft Outlook!")
    }

    fn read_value_matrix(v: &VARIANT) -> Vec<Vec<String>> {
        let rv = raw_var(v);
        let vt = rv.vt;
        if vt == VT_EMPTY.0 || vt == VT_NULL.0 {
            return Vec::new();
        }
        if (vt & VT_ARRAY.0) == 0 {
            return vec![vec![var_to_cell_str(v)]];
        }
        unsafe {
            let psa: *const SAFEARRAY = rv.val.parray;
            if psa.is_null() {
                return Vec::new();
            }
            let dims = (*psa).cDims;
            if dims == 1 {
                let Ok(lb1) = SafeArrayGetLBound(psa, 1) else {
                    return Vec::new();
                };
                let Ok(ub1) = SafeArrayGetUBound(psa, 1) else {
                    return Vec::new();
                };
                let mut row = Vec::new();
                for i in lb1..=ub1 {
                    let mut elem = OwnedVar(VARIANT::default());
                    if SafeArrayGetElement(psa, &i, &mut elem.0 as *mut VARIANT as *mut c_void).is_ok() {
                        row.push(var_to_cell_str(&elem));
                    } else {
                        row.push(String::new());
                    }
                }
                return vec![row];
            } else if dims == 2 {
                let (Ok(r_lo), Ok(r_hi), Ok(c_lo), Ok(c_hi)) = (
                    SafeArrayGetLBound(psa, 1),
                    SafeArrayGetUBound(psa, 1),
                    SafeArrayGetLBound(psa, 2),
                    SafeArrayGetUBound(psa, 2),
                ) else {
                    return Vec::new();
                };
                let mut grid = Vec::with_capacity((r_hi - r_lo + 1).max(0) as usize);
                for r in r_lo..=r_hi {
                    let mut row = Vec::with_capacity((c_hi - c_lo + 1).max(0) as usize);
                    for c in c_lo..=c_hi {
                        // OLE Automation SafeArrayGetElement puts right-most dim (col) at [0]
                        // and left-most dim (row) at [cDims - 1].
                        let indices = [c, r];
                        let mut elem = OwnedVar(VARIANT::default());
                        if SafeArrayGetElement(
                            psa,
                            indices.as_ptr(),
                            &mut elem.0 as *mut VARIANT as *mut c_void,
                        )
                        .is_ok()
                        {
                            row.push(var_to_cell_str(&elem));
                        } else {
                            row.push(String::new());
                        }
                    }
                    grid.push(row);
                }
                return grid;
            }
        }
        Vec::new()
    }

    fn parse_excel_com_worker(
        file_path: String,
        requested_sheet: Option<String>,
        max_r_hint: Option<usize>,
        max_c_hint: Option<usize>,
        pid_tx: mpsc::Sender<u32>,
        local_cancel: &AtomicBool,
    ) -> Option<ParseExcelResult> {
        let _co = CoGuard::init_sta();
        let excel = create_dispatch("Excel.Application", true).ok()?;
        let pid = disp_get(&excel, "Hwnd", Vec::new())
            .ok()
            .and_then(|v| var_to_i64(&v))
            .and_then(register_excel_hwnd);
        if let Some(p) = pid {
            let _ = pid_tx.send(p);
        }

        struct ExcelCleanup {
            excel: IDispatch,
            wb: Option<IDispatch>,
            pid: Option<u32>,
        }
        impl Drop for ExcelCleanup {
            fn drop(&mut self) {
                if let Some(wb) = self.wb.take() {
                    let _ = disp_call(&wb, "Close", vec![var_bool(false)]);
                    drop(wb);
                }
                let _ = disp_call(&self.excel, "Quit", Vec::new());
                unregister_excel_pid(self.pid);
            }
        }

        let mut cleanup = ExcelCleanup {
            excel: excel.clone(),
            wb: None,
            pid,
        };

        if local_cancel.load(Ordering::Relaxed) {
            return None;
        }

        let _ = disp_put(&excel, "Visible", var_bool(false));
        let _ = disp_put(&excel, "DisplayAlerts", var_bool(false));
        let _ = disp_put(&excel, "ScreenUpdating", var_bool(false));
        let _ = disp_put(&excel, "EnableEvents", var_bool(false));
        let _ = disp_put(&excel, "AskToUpdateLinks", var_bool(false));
        let _ = disp_put(&excel, "AutomationSecurity", var_i32(3));
        let _ = disp_put(&excel, "Calculation", var_i32(-4135));

        let abs_path = std::fs::canonicalize(&file_path)
            .map(|p| {
                let s = p.to_string_lossy().to_string();
                s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
            })
            .unwrap_or(file_path);

        let wbs_var = disp_get(&excel, "Workbooks", Vec::new()).ok()?;
        let wbs = var_to_disp(&wbs_var).ok()?;
        let wb_var = disp_call(
            &wbs,
            "Open",
            vec![var_str(abs_path.as_str()), var_i32(0), var_bool(true)],
        )
        .ok()?;
        let wb = var_to_disp(&wb_var).ok()?;
        cleanup.wb = Some(wb.clone());

        if local_cancel.load(Ordering::Relaxed) {
            return None;
        }

        let sheets_var = disp_get(&wb, "Worksheets", Vec::new()).ok()?;
        let sheets_disp = var_to_disp(&sheets_var).ok()?;
        let count_var = disp_get(&sheets_disp, "Count", Vec::new()).ok()?;
        let count = var_to_i64(&count_var).unwrap_or(0).max(0) as i32;
        if count == 0 {
            return Some(ParseExcelResult::err("Workbook contains no sheets."));
        }

        let mut sheet_names = Vec::new();
        for i in 1..=count {
            if let Ok(s_var) = disp_get(&sheets_disp, "Item", vec![var_i32(i)]) {
                if let Ok(s_disp) = var_to_disp(&s_var) {
                    if let Ok(n_var) = disp_get(&s_disp, "Name", Vec::new()) {
                        sheet_names.push(var_to_cell_str(&n_var));
                    }
                }
            }
        }
        if sheet_names.is_empty() {
            return Some(ParseExcelResult::err("Workbook contains no sheets."));
        }

        let active_sheet = requested_sheet
            .filter(|req| sheet_names.iter().any(|s| s == req))
            .unwrap_or_else(|| sheet_names[0].clone());

        let ws_var = disp_get(&sheets_disp, "Item", vec![var_str(active_sheet.as_str())]).ok()?;
        let ws = var_to_disp(&ws_var).ok()?;

        let (start_r, start_c, end_r, end_c) = if let (Some(mr), Some(mc)) = (max_r_hint, max_c_hint) {
            (1i32, 1i32, mr.clamp(1, COM_MAX_ROWS) as i32, mc.clamp(1, MAX_SCAN_COLS) as i32)
        } else {
            let used_var = disp_get(&ws, "UsedRange", Vec::new()).ok()?;
            let used = var_to_disp(&used_var).ok()?;
            let sr_var = disp_get(&used, "Row", Vec::new()).ok()?;
            let sc_var = disp_get(&used, "Column", Vec::new()).ok()?;
            let rows_var = disp_get(&used, "Rows", Vec::new()).ok()?;
            let cols_var = disp_get(&used, "Columns", Vec::new()).ok()?;
            let sr = var_to_i64(&sr_var).unwrap_or(1) as i32;
            let sc = var_to_i64(&sc_var).unwrap_or(1) as i32;
            let rows_disp = var_to_disp(&rows_var).ok()?;
            let cols_disp = var_to_disp(&cols_var).ok()?;
            let rc_var = disp_get(&rows_disp, "Count", Vec::new()).ok()?;
            let cc_var = disp_get(&cols_disp, "Count", Vec::new()).ok()?;
            let rc = var_to_i64(&rc_var).unwrap_or(0) as i32;
            let cc = var_to_i64(&cc_var).unwrap_or(0) as i32;
            if rc <= 0 || cc <= 0 {
                return Some(ParseExcelResult::err(format!("Worksheet '{active_sheet}' is empty.")));
            }
            if rc as usize > COM_MAX_ROWS {
                return Some(ParseExcelResult::err(format!(
                    "Legacy .xls file exceeds {COM_MAX_ROWS} rows for Excel COM. Please save it as .xlsx for high-capacity loading."
                )));
            }
            let ec = sc + (cc.min(MAX_SCAN_COLS as i32)) - 1;
            let er = sr + rc - 1;
            (sr, sc, er, ec)
        };

        let start_col_0 = (start_c - 1).max(0) as usize;
        let end_col_0 = (end_c - 1).max(0) as usize;
        let range_addr = format!(
            "{}{}:{}{}",
            col_letter(start_col_0),
            start_r,
            col_letter(end_col_0),
            end_r
        );
        let rng_var = disp_get(&ws, "Range", vec![var_str(range_addr.as_str())]).ok()?;
        let rng_disp = var_to_disp(&rng_var).ok()?;
        let val_var = disp_get(&rng_disp, "Value", Vec::new()).ok()?;
        let mut grid = read_value_matrix(&val_var);
        while grid
            .last()
            .map(|r| r.iter().all(|v| v.is_empty()))
            .unwrap_or(false)
        {
            grid.pop();
        }
        if grid.is_empty() {
            return Some(ParseExcelResult::err(format!(
                "Worksheet '{active_sheet}' is empty."
            )));
        }

        let Some((header_row_idx, header_cols)) = find_header_row(&grid) else {
            return Some(ParseExcelResult::err(
                "Could not find an 'RSE' or 'Region' header column in this sheet.",
            ));
        };

        let mut active_col_indices: Vec<usize> = header_cols.iter().map(|h| h.idx).collect();
        active_col_indices.sort_unstable();
        active_col_indices.dedup();

        let num_rows = grid.len();
        let num_cols = grid[0].len();
        if (num_rows - header_row_idx) * active_col_indices.len() > COM_MAX_CELLS {
            return None;
        }

        let mut style_grid: Vec<Vec<Option<CellStyle>>> = vec![vec![None; num_cols]; num_rows];
        let mut merge_master: HashMap<String, (usize, usize)> = HashMap::new();
        let mut merge_covered: HashSet<String> = HashSet::new();
        let mut seen_merge_addrs: HashSet<String> = HashSet::new();
        let mut extras = GridExtras::default();

        // Check hidden columns and read Excel column widths once per active column.
        let mut visible_col_indices: Vec<usize> = Vec::with_capacity(active_col_indices.len());
        for &c in &active_col_indices {
            let excel_c = start_c + (c as i32);
            let mut is_hidden = false;
            if let Ok(col_var) = disp_get(&ws, "Columns", vec![var_i32(excel_c)]) {
                if let Ok(col_disp) = var_to_disp(&col_var) {
                    if disp_get(&col_disp, "Hidden", Vec::new())
                        .map(|v| var_to_bool(&v))
                        .unwrap_or(false)
                    {
                        is_hidden = true;
                        extras.hidden_cols.insert(c);
                    } else if let Some(px) = disp_get(&col_disp, "ColumnWidth", Vec::new())
                        .ok()
                        .and_then(|v| var_to_f64(&v))
                        .and_then(excel_col_width_to_px)
                    {
                        extras.col_widths.insert(c, px);
                    }
                }
            }
            if !is_hidden {
                visible_col_indices.push(c);
            }
        }

        let scan_start_r = header_row_idx.saturating_sub(2);
        for r in scan_start_r..num_rows {
            if local_cancel.load(Ordering::Relaxed) {
                return None;
            }
            if grid[r].iter().all(|v| v.is_empty()) {
                continue;
            }
            let excel_r = start_r + (r as i32);
            if let Ok(row_var) = disp_get(&ws, "Rows", vec![var_i32(excel_r)]) {
                if let Ok(row_disp) = var_to_disp(&row_var) {
                    if disp_get(&row_disp, "Hidden", Vec::new())
                        .map(|v| var_to_bool(&v))
                        .unwrap_or(false)
                    {
                        extras.hidden_rows.insert(r);
                        continue;
                    }
                }
            }
            for &c in &visible_col_indices {
                let excel_c = start_c + (c as i32);
                let cell_addr = format!("{}{}", col_letter((excel_c - 1) as usize), excel_r);
                let Ok(cell_var) = disp_get(&ws, "Range", vec![var_str(cell_addr.as_str())]) else {
                    continue;
                };
                let Ok(cell) = var_to_disp(&cell_var) else {
                    continue;
                };

                if let Ok(txt_var) = disp_get(&cell, "Text", Vec::new()) {
                    let txt = var_to_cell_str(&txt_var);
                    let is_overflow = !txt.is_empty() && txt.chars().all(|ch| ch == '#');
                    if !txt.is_empty() && !is_overflow {
                        grid[r][c] = txt;
                    }
                }

                if let Ok(mc_var) = disp_get(&cell, "MergeCells", Vec::new()) {
                    if var_to_bool(&mc_var) {
                        if let Ok(ma_var) = disp_get(&cell, "MergeArea", Vec::new()) {
                            if let Ok(ma) = var_to_disp(&ma_var) {
                                let addr = disp_get(&ma, "Address", Vec::new())
                                    .map(|v| var_to_cell_str(&v))
                                    .unwrap_or_default();
                                if !addr.is_empty() && seen_merge_addrs.insert(addr) {
                                    let top_r_i = disp_get(&ma, "Row", Vec::new())
                                        .ok()
                                        .and_then(|v| var_to_i64(&v))
                                        .unwrap_or(1)
                                        as i32
                                        - start_r;
                                    let left_c_i = disp_get(&ma, "Column", Vec::new())
                                        .ok()
                                        .and_then(|v| var_to_i64(&v))
                                        .unwrap_or(1)
                                        - start_c as i64;
                                    let rs = disp_get(&ma, "Rows", Vec::new())
                                        .ok()
                                        .and_then(|v| var_to_disp(&v).ok())
                                        .and_then(|d| disp_get(&d, "Count", Vec::new()).ok())
                                        .and_then(|v| var_to_i64(&v))
                                        .unwrap_or(1)
                                        .max(1) as usize;
                                    let cs = disp_get(&ma, "Columns", Vec::new())
                                        .ok()
                                        .and_then(|v| var_to_disp(&v).ok())
                                        .and_then(|d| disp_get(&d, "Count", Vec::new()).ok())
                                        .and_then(|v| var_to_i64(&v))
                                        .unwrap_or(1)
                                        .max(1) as usize;

                                    if top_r_i >= 0 && left_c_i >= 0 {
                                        let top_r = top_r_i as usize;
                                        let left_c = left_c_i as usize;
                                        if top_r < num_rows && left_c < num_cols {
                                            let top_val = grid[top_r][left_c].clone();
                                            if rs > 1 || cs > 1 {
                                                merge_master.insert(format!("{top_r}:{left_c}"), (rs, cs));
                                            }
                                            for rr in top_r..(top_r + rs).min(num_rows) {
                                                for cc in left_c..(left_c + cs).min(num_cols) {
                                                    if !(rr == top_r && cc == left_c) && (rs > 1 || cs > 1) {
                                                        merge_covered.insert(format!("{rr}:{cc}"));
                                                    }
                                                    if grid[rr][cc].is_empty() && !top_val.is_empty() {
                                                        grid[rr][cc] = top_val.clone();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if let Ok(df_var) = disp_get(&cell, "DisplayFormat", Vec::new()) {
                    if let Ok(df) = var_to_disp(&df_var) {
                        let mut st = CellStyle::default();
                        let mut has_any = false;
                        if let Ok(int_var) = disp_get(&df, "Interior", Vec::new()) {
                            if let Ok(int_disp) = var_to_disp(&int_var) {
                                let ci = disp_get(&int_disp, "ColorIndex", Vec::new())
                                    .ok()
                                    .and_then(|v| var_to_i64(&v))
                                    .unwrap_or(-4142);
                                if ci != -4142 {
                                    if let Some(bg) = disp_get(&int_disp, "Color", Vec::new())
                                        .ok()
                                        .and_then(|v| var_to_i64(&v))
                                        .and_then(bgr_int_to_hex)
                                    {
                                        st.bg = Some(bg);
                                        has_any = true;
                                    }
                                }
                            }
                        }
                        if let Ok(fnt_var) = disp_get(&df, "Font", Vec::new()) {
                            if let Ok(fnt) = var_to_disp(&fnt_var) {
                                if let Some(fg) = disp_get(&fnt, "Color", Vec::new())
                                    .ok()
                                    .and_then(|v| var_to_i64(&v))
                                    .and_then(bgr_int_to_hex)
                                {
                                    st.color = Some(fg);
                                    has_any = true;
                                }
                                if disp_get(&fnt, "Bold", Vec::new())
                                    .map(|v| var_to_bool(&v))
                                    .unwrap_or(false)
                                {
                                    st.bold = Some(true);
                                    has_any = true;
                                }
                                if disp_get(&fnt, "Italic", Vec::new())
                                    .map(|v| var_to_bool(&v))
                                    .unwrap_or(false)
                                {
                                    st.italic = Some(true);
                                    has_any = true;
                                }
                                if let Some(ul) = disp_get(&fnt, "Underline", Vec::new())
                                    .ok()
                                    .and_then(|v| var_to_i64(&v))
                                {
                                    if ul != -4142 && ul != 0 {
                                        st.underline = Some(true);
                                        has_any = true;
                                    }
                                }
                                if disp_get(&fnt, "Strikethrough", Vec::new())
                                    .map(|v| var_to_bool(&v))
                                    .unwrap_or(false)
                                {
                                    st.strike = Some(true);
                                    has_any = true;
                                }
                                if let Some(pt) = disp_get(&fnt, "Size", Vec::new())
                                    .ok()
                                    .and_then(|v| var_to_f64(&v))
                                    .and_then(format_pt)
                                {
                                    st.fs = Some(pt);
                                    has_any = true;
                                }
                                if let Ok(fn_var) = disp_get(&fnt, "Name", Vec::new()) {
                                    let fname = var_to_cell_str(&fn_var);
                                    if !fname.is_empty() {
                                        st.ff = Some(fname);
                                        has_any = true;
                                    }
                                }
                            }
                        }
                        if disp_get(&df, "WrapText", Vec::new())
                            .map(|v| var_to_bool(&v))
                            .unwrap_or(false)
                        {
                            st.wrap = Some(true);
                            has_any = true;
                        }
                        if let Some(va) = disp_get(&df, "VerticalAlignment", Vec::new())
                            .ok()
                            .and_then(|v| var_to_i64(&v))
                        {
                            let v_str = match va {
                                -4160 => Some("top"),
                                -4107 => Some("bottom"),
                                _ => None,
                            };
                            if let Some(vs) = v_str {
                                st.va = Some(vs.to_string());
                                has_any = true;
                            }
                        }
                        let mut is_general_align = false;
                        if let Some(ha) = disp_get(&df, "HorizontalAlignment", Vec::new())
                            .ok()
                            .and_then(|v| var_to_i64(&v))
                        {
                            let al = match ha {
                                -4131 => Some("left"),
                                -4108 => Some("center"),
                                -4152 => Some("right"),
                                1 => {
                                    is_general_align = true;
                                    None
                                }
                                _ => None,
                            };
                            if let Some(a) = al {
                                st.align = Some(a.to_string());
                                has_any = true;
                            }
                        }
                        if is_general_align && r > header_row_idx {
                            let cell_txt = grid[r][c].trim();
                            if !cell_txt.is_empty() {
                                let clean_num = cell_txt.trim_end_matches('%').replace(',', "");
                                if clean_num.parse::<f64>().is_err() {
                                    st.align = Some("left".to_string());
                                    has_any = true;
                                }
                            }
                        }
                        if let Ok(borders_var) = disp_get(&df, "Borders", Vec::new()) {
                            if let Ok(borders) = var_to_disp(&borders_var) {
                                if let Some(bl) = read_com_border_css(&borders, 7) {
                                    st.bl = Some(bl);
                                    has_any = true;
                                }
                                if let Some(bt) = read_com_border_css(&borders, 8) {
                                    st.bt = Some(bt);
                                    has_any = true;
                                }
                                if let Some(bb) = read_com_border_css(&borders, 9) {
                                    st.bb = Some(bb);
                                    has_any = true;
                                }
                                if let Some(br) = read_com_border_css(&borders, 10) {
                                    st.br = Some(br);
                                    has_any = true;
                                }
                            }
                        }
                        if has_any {
                            if let Some(slot) = style_grid.get_mut(r).and_then(|row| row.get_mut(c)) {
                                *slot = Some(st);
                            }
                        }
                    }
                }
            }
        }

        for (key, &(rs, cs)) in &merge_master {
            if rs <= 1 && cs <= 1 {
                continue;
            }
            let mut parts = key.split(':');
            let (Some(r1), Some(c1)) = (
                parts.next().and_then(|s| s.parse::<usize>().ok()),
                parts.next().and_then(|s| s.parse::<usize>().ok()),
            ) else {
                continue;
            };
            let bot_r = (r1 + rs - 1).min(num_rows.saturating_sub(1));
            let right_c = (c1 + cs - 1).min(num_cols.saturating_sub(1));
            let bot_bb = style_grid
                .get(bot_r)
                .and_then(|row| row.get(c1))
                .and_then(|s| s.as_ref())
                .and_then(|s| s.bb.clone());
            let right_br = style_grid
                .get(r1)
                .and_then(|row| row.get(right_c))
                .and_then(|s| s.as_ref())
                .and_then(|s| s.br.clone());
            if bot_bb.is_some() || right_br.is_some() {
                if let Some(slot) = style_grid.get_mut(r1).and_then(|row| row.get_mut(c1)) {
                    let st = slot.get_or_insert_with(CellStyle::default);
                    if let Some(bb) = bot_bb {
                        st.bb = Some(bb);
                    }
                    if let Some(br) = right_br {
                        st.br = Some(br);
                    }
                }
            }
        }

        Some(build_regions_from_grid(
            &grid,
            &style_grid,
            &merge_master,
            &merge_covered,
            &extras,
            header_row_idx,
            header_cols,
            sheet_names,
            active_sheet,
            "Excel DisplayFormat",
        ))
    }

    pub fn parse_excel_com_displayformat(
        file_path: &Path,
        requested_sheet: Option<&str>,
        max_r_hint: Option<usize>,
        max_c_hint: Option<usize>,
        cancel_flag: &AtomicBool,
    ) -> Option<ParseExcelResult> {
        let _guard = EXCEL_LOCK.lock().ok()?;
        if cancel_flag.load(Ordering::Relaxed) {
            return None;
        }
        let fp = file_path.to_string_lossy().to_string();
        let req = requested_sheet.map(|s| s.to_string());
        let (res_tx, res_rx) = mpsc::channel();
        let (pid_tx, pid_rx) = mpsc::channel();
        let local_cancel = std::sync::Arc::new(AtomicBool::new(false));
        let lc_worker = local_cancel.clone();

        std::thread::spawn(move || {
            let out = parse_excel_com_worker(fp, req, max_r_hint, max_c_hint, pid_tx, &lc_worker);
            let _ = res_tx.send(out);
        });

        let mut captured_pid = None;
        let deadline = std::time::Instant::now() + Duration::from_secs(COM_TIMEOUT_SECS);
        loop {
            if captured_pid.is_none() {
                if let Ok(p) = pid_rx.try_recv() {
                    captured_pid = Some(p);
                }
            }
            if cancel_flag.load(Ordering::Relaxed) {
                local_cancel.store(true, Ordering::Relaxed);
                if let Some(p) = captured_pid.or_else(|| pid_rx.try_recv().ok()) {
                    terminate_pid(p);
                }
                return None;
            }
            match res_rx.recv_timeout(Duration::from_millis(200)) {
                Ok(res) => return res,
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if std::time::Instant::now() >= deadline {
                        local_cancel.store(true, Ordering::Relaxed);
                        if let Some(p) = captured_pid.or_else(|| pid_rx.try_recv().ok()) {
                            terminate_pid(p);
                        }
                        return None;
                    }
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn kill_all_active_excel() {}
    pub fn open_outlook_draft(_to: &str, _cc: &str, _subject: &str, _html: &str) -> String {
        "Outlook COM is only available on Windows; use .EML export instead.".to_string()
    }
    pub fn batch_outlook_drafts(_drafts: &[OutlookDraft]) -> String {
        "Outlook COM is only available on Windows; use .ZIP export instead.".to_string()
    }
    pub fn parse_excel_com_displayformat(
        _file_path: &Path,
        _requested_sheet: Option<&str>,
        _max_r_hint: Option<usize>,
        _max_c_hint: Option<usize>,
        _cancel_flag: &AtomicBool,
    ) -> Option<ParseExcelResult> {
        None
    }
}

pub use imp::{
    batch_outlook_drafts, kill_all_active_excel, open_outlook_draft,
    parse_excel_com_displayformat,
};
