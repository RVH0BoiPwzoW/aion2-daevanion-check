use crate::{
    drawing::wide,
    windows::{self, APPLY},
};
use daevanion_check::{
    calculation::{Calculation, Progress},
    model::Database,
    optimizer::{self, BOARD_NAMES, CLASS_NAMES, Graph, Options, ResultSet},
};
use std::{
    ptr::{null, null_mut},
    sync::Arc,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
};
const JOB: i32 = 100;
const POINTS: i32 = 101;
const AUTO: i32 = 102;
const REQUIRED: i32 = 103;
const PRIORITY: i32 = 104;
const ALL: i32 = 105;
const NONE: i32 = 106;
const UP: i32 = 107;
const DOWN: i32 = 108;
const CALCULATE: i32 = 109;
const CANCEL: i32 = 110;
const APPLY_RESULT: i32 = 111;
const SAVE: i32 = 112;
const STATUS: i32 = 113;
const SUMMARY: i32 = 114;
const LINK: i32 = 115;
const LEFT: i32 = 116;
const RIGHT: i32 = 117;
const LABEL_JOB: i32 = 118;
const LABEL_POINTS: i32 = 119;
const SPINNER: i32 = 120;
struct Dialog {
    hwnd: HWND,
    owner: HWND,
    db: Arc<Database>,
    options: Options,
    font: HFONT,
    font_owned: bool,
    names: Vec<String>,
    priority: Vec<String>,
    result: Option<(Options, ResultSet)>,
    calculation: Option<Calculation>,
    closing: bool,
    loading: bool,
    dispatching: bool,
}
impl Drop for Dialog {
    fn drop(&mut self) {
        if self.font_owned {
            unsafe {
                DeleteObject(self.font);
            }
        }
    }
}
unsafe fn control(hwnd: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(hwnd, id) }
}
unsafe fn send(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(hwnd, msg, w, l) }
}
unsafe fn enabled(hwnd: HWND, id: i32, value: bool) {
    unsafe {
        EnableWindow(control(hwnd, id), value as i32);
    }
}
unsafe fn caption(hwnd: HWND, id: i32, text: &str) {
    unsafe { windows::set_text(control(hwnd, id), text) }
}
unsafe fn checked(hwnd: HWND, id: i32) -> bool {
    unsafe { send(control(hwnd, id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize }
}
pub unsafe fn create(
    owner: HWND,
    db: Arc<Database>,
    options: Options,
    points: Option<u32>,
    font: HFONT,
) -> HWND {
    unsafe {
        let mut dialog = Box::new(Dialog {
            hwnd: null_mut(),
            owner,
            db,
            options,
            font,
            font_owned: false,
            names: vec![],
            priority: vec![],
            result: None,
            calculation: None,
            closing: false,
            loading: true,
            dispatching: false,
        });
        if let Some(points) = points {
            dialog.options.available_points = points
        }
        dialog.options.available_points = dialog.options.available_points.min(1_000_000);
        let s = windows::scale(owner);
        let mut bounds = RECT {
            left: 0,
            top: 0,
            right: (790. * s) as i32,
            bottom: (650. * s) as i32,
        };
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX;
        AdjustWindowRectEx(&mut bounds, style, 0, 0);
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let x = (GetSystemMetrics(SM_CXSCREEN) - width) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - height) / 2;
        let ptr = Box::into_raw(dialog);
        let hwnd = CreateWindowExW(
            0,
            wide("DaevanionOptimization").as_ptr(),
            wide("데바니온 최적화").as_ptr(),
            style,
            x,
            y,
            width,
            height,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            ptr.cast(),
        );
        if hwnd.is_null() {
            drop(Box::from_raw(ptr));
            return hwnd;
        }
        let d = &mut *ptr;
        d.hwnd = hwnd;
        d.dispatching = true;
        d.update_font();
        d.initialize();
        d.loading = false;
        d.dispatching = false;
        caption(
            hwnd,
            STATUS,
            &points
                .map(|n| format!("로그인 총 {n}포인트 확인 · 자동 계산은 수신 총량을 사용합니다."))
                .unwrap_or_else(|| {
                    "로그인 전에도 수동으로 조건을 지정해 계산할 수 있습니다.".into()
                }),
        );
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        hwnd
    }
}
impl Dialog {
    unsafe fn update_font(&mut self) {
        unsafe {
            use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi};
            let mut metrics: NONCLIENTMETRICSW = std::mem::zeroed();
            metrics.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
            if SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS,
                metrics.cbSize,
                (&mut metrics as *mut NONCLIENTMETRICSW).cast(),
                0,
                GetDpiForWindow(self.hwnd),
            ) == 0
            {
                return;
            }
            let font = CreateFontIndirectW(&metrics.lfMessageFont);
            if font.is_null() {
                return;
            }
            let old = self.font;
            let owned = self.font_owned;
            self.font = font;
            self.font_owned = true;
            for id in 100..=120 {
                let child = control(self.hwnd, id);
                if !child.is_null() {
                    send(child, WM_SETFONT, font as usize, 1);
                }
            }
            if owned {
                DeleteObject(old);
            }
        }
    }
    unsafe fn add(&self, id: i32, class: &str, text: &str, style: u32, ex: u32) {
        unsafe {
            let hwnd = CreateWindowExW(
                ex,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                self.hwnd,
                id as usize as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            send(hwnd, WM_SETFONT, self.font as usize, 1);
        }
    }
    unsafe fn initialize(&mut self) {
        unsafe {
            self.add(LABEL_JOB, "STATIC", "직업", 0, 0);
            self.add(LABEL_POINTS, "STATIC", "총 가용 포인트", 0, 0);
            self.add(
                JOB,
                "COMBOBOX",
                "",
                CBS_DROPDOWNLIST as u32 | WS_TABSTOP | WS_VSCROLL,
                0,
            );
            self.add(
                POINTS,
                "EDIT",
                "",
                ES_NUMBER as u32 | WS_TABSTOP,
                WS_EX_CLIENTEDGE,
            );
            self.add(
                SPINNER,
                "msctls_updown32",
                "",
                UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS,
                0,
            );
            send(
                control(self.hwnd, SPINNER),
                UDM_SETBUDDY,
                control(self.hwnd, POINTS) as usize,
                0,
            );
            send(control(self.hwnd, SPINNER), UDM_SETRANGE32, 0, 1000000);
            self.add(
                AUTO,
                "BUTTON",
                "로그인 시 자동 계산",
                BS_AUTOCHECKBOX as u32 | WS_TABSTOP,
                0,
            );
            self.add(
                LEFT,
                "BUTTON",
                "우선 적용할 특수 노드 (같은 이름의 모든 칸)",
                BS_GROUPBOX as u32,
                0,
            );
            self.add(
                RIGHT,
                "BUTTON",
                "일반 노드 우선순위 (위가 우선)",
                BS_GROUPBOX as u32,
                0,
            );
            self.add(
                REQUIRED,
                "SysListView32",
                "",
                LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL | WS_TABSTOP,
                WS_EX_CLIENTEDGE,
            );
            send(
                control(self.hwnd, REQUIRED),
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                0,
                (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT) as isize,
            );
            let mut column: LVCOLUMNW = std::mem::zeroed();
            column.mask = LVCF_WIDTH;
            column.cx = 450;
            send(
                control(self.hwnd, REQUIRED),
                LVM_INSERTCOLUMNW,
                0,
                (&column as *const LVCOLUMNW) as isize,
            );
            self.add(
                PRIORITY,
                "LISTBOX",
                "",
                LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32 | WS_VSCROLL | WS_TABSTOP,
                WS_EX_CLIENTEDGE,
            );
            for (id, text) in [
                (ALL, "전체 선택"),
                (NONE, "전체 해제"),
                (UP, "위로"),
                (DOWN, "아래로"),
                (CALCULATE, "최적화 계산"),
                (CANCEL, "계산 취소"),
                (APPLY_RESULT, "목표에 적용"),
                (SAVE, "설정 저장"),
            ] {
                self.add(id, "BUTTON", text, BS_PUSHBUTTON as u32 | WS_TABSTOP, 0);
            }
            self.add(STATUS, "STATIC", "", 0, 0);
            self.add(
                SUMMARY,
                "EDIT",
                "",
                ES_MULTILINE as u32
                    | ES_READONLY as u32
                    | ES_AUTOHSCROLL as u32
                    | ES_AUTOVSCROLL as u32
                    | WS_HSCROLL
                    | WS_VSCROLL
                    | WS_TABSTOP,
                WS_EX_CLIENTEDGE,
            );
            self.add(
                LINK,
                "SysLink",
                "<a>최적화 알고리즘 원문 게시글</a>",
                WS_TABSTOP,
                0,
            );
            for name in CLASS_NAMES {
                send(
                    control(self.hwnd, JOB),
                    CB_ADDSTRING,
                    0,
                    wide(name).as_ptr() as isize,
                );
            }
            send(
                control(self.hwnd, JOB),
                CB_SETCURSEL,
                self.options.class_id.clamp(1, 9) as usize - 1,
                0,
            );
            caption(
                self.hwnd,
                POINTS,
                &self.options.available_points.to_string(),
            );
            send(
                control(self.hwnd, AUTO),
                BM_SETCHECK,
                if self.options.auto_on_login {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                } as usize,
                0,
            );
            self.priority = self.options.common_priority.clone();
            if self.priority.len() != 6
                || self
                    .priority
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    != 6
                || self
                    .priority
                    .iter()
                    .any(|p| !optimizer::default_priority().contains(p))
            {
                self.priority = optimizer::default_priority()
            }
            self.fill_priority(0);
            self.fill_required(self.options.required_names.clone());
            self.layout();
            self.busy(false);
        }
    }
    unsafe fn layout(&self) {
        unsafe {
            let c = windows::client(self.hwnd);
            let s = windows::scale(self.hwnd);
            let (w, h) = (c.right as f64 / s, c.bottom as f64 / s);
            let inner = w - 24.;
            let free = (h - 24. - 38. - 34. - 35. - 28.).max(120.);
            let groups = (free * 0.6).floor();
            let summary = free - groups;
            let left = ((inner - 6.) * 0.65).floor();
            let y = 50.;
            let status_y = y + groups;
            let buttons_y = status_y + 34.;
            let summary_y = buttons_y + 35.;
            let position = |id, x: f64, y: f64, w: f64, h: f64| {
                SetWindowPos(
                    control(self.hwnd, id),
                    null_mut(),
                    (x * s).round() as i32,
                    (y * s).round() as i32,
                    (w * s).round() as i32,
                    (h * s).round() as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            };
            position(LABEL_JOB, 18., 19., 32., 22.);
            position(JOB, 60., 18., 110., 260.);
            position(LABEL_POINTS, 187., 19., 100., 22.);
            position(POINTS, 291., 18., 100., 23.);
            position(SPINNER, 373., 18., 18., 23.);
            position(AUTO, 412., 20., 134., 19.);
            position(LEFT, 18., y + 6., left - 6., groups - 12.);
            position(RIGHT, 18. + left, y + 6., inner - left - 12., groups - 12.);
            position(REQUIRED, 29., y + 33., left - 28., groups - 82.);
            position(
                PRIORITY,
                29. + left,
                y + 33.,
                inner - left - 34.,
                groups - 82.,
            );
            position(ALL, 32., y + groups - 40., 75., 25.);
            position(NONE, 113., y + groups - 40., 75., 25.);
            position(UP, 32. + left, y + groups - 40., 75., 25.);
            position(DOWN, 113. + left, y + groups - 40., 75., 25.);
            position(STATUS, 15., status_y, inner - 6., 26.);
            for (id, x, width) in [
                (CALCULATE, 18., 81.),
                (CANCEL, 105., 75.),
                (APPLY_RESULT, 186., 81.),
                (SAVE, 273., 75.),
            ] {
                position(id, x, buttons_y + 6., width, 25.);
            }
            position(SUMMARY, 15., summary_y + 3., inner - 6., summary - 6.);
            position(LINK, 15., summary_y + summary + 7., 300., 22.);
            send(
                control(self.hwnd, REQUIRED),
                LVM_SETCOLUMNWIDTH,
                0,
                windows::client(control(self.hwnd, REQUIRED)).right as isize,
            );
            InvalidateRect(self.hwnd, null(), 1);
        }
    }
    unsafe fn fill_priority(&self, selection: usize) {
        unsafe {
            let hwnd = control(self.hwnd, PRIORITY);
            send(hwnd, LB_RESETCONTENT, 0, 0);
            for name in &self.priority {
                send(hwnd, LB_ADDSTRING, 0, wide(name).as_ptr() as isize);
            }
            send(hwnd, LB_SETCURSEL, selection, 0);
        }
    }
    unsafe fn fill_required(&mut self, selected: Option<Vec<String>>) {
        unsafe {
            self.loading = true;
            let class = send(control(self.hwnd, JOB), CB_GETCURSEL, 0, 0) as u32 + 1;
            let graph = Graph::for_class(&self.db, class).unwrap();
            let selected = selected.unwrap_or_else(|| graph.default_names());
            let mut groups =
                std::collections::BTreeMap::<String, Vec<&daevanion_check::model::Node>>::new();
            for n in graph
                .nodes
                .iter()
                .filter(|n| !n.auto_learn && n.grade != "Common")
            {
                groups.entry(n.name.clone()).or_default().push(n);
            }
            let mut groups = groups.into_iter().collect::<Vec<_>>();
            groups.sort_by(|a, b| {
                b.1.iter()
                    .map(|n| n.cost)
                    .max()
                    .cmp(&a.1.iter().map(|n| n.cost).max())
                    .then_with(|| windows::locale_compare(&a.0, &b.0))
            });
            let hwnd = control(self.hwnd, REQUIRED);
            send(hwnd, LVM_DELETEALLITEMS, 0, 0);
            self.names.clear();
            for (i, (name, nodes)) in groups.iter().enumerate() {
                let mut grades = vec![];
                for n in nodes {
                    let grade = match n.cost {
                        4 => "유일",
                        3 => "전승",
                        _ => "희귀",
                    };
                    if !grades.contains(&grade) {
                        grades.push(grade)
                    }
                }
                let text = wide(&format!(
                    "[{}] {} ({}칸)",
                    grades.join("·"),
                    name,
                    nodes.len()
                ));
                let item = LVITEMW {
                    mask: LVIF_TEXT | LVIF_STATE,
                    iItem: i as i32,
                    iSubItem: 0,
                    pszText: text.as_ptr() as *mut u16,
                    stateMask: LVIS_STATEIMAGEMASK,
                    state: if selected.contains(name) {
                        2 << 12
                    } else {
                        1 << 12
                    },
                    ..std::mem::zeroed()
                };
                send(hwnd, LVM_INSERTITEMW, 0, (&item as *const LVITEMW) as isize);
                send(
                    hwnd,
                    LVM_SETITEMSTATE,
                    i,
                    (&item as *const LVITEMW) as isize,
                );
                self.names.push(name.clone());
            }
            self.loading = false;
        }
    }
    unsafe fn busy(&self, value: bool) {
        unsafe {
            for id in [
                JOB, POINTS, SPINNER, REQUIRED, PRIORITY, ALL, NONE, UP, DOWN, CALCULATE, AUTO,
                SAVE,
            ] {
                enabled(self.hwnd, id, !value)
            }
            enabled(self.hwnd, CANCEL, value);
            enabled(self.hwnd, APPLY_RESULT, !value && self.result.is_some());
        }
    }
    unsafe fn invalidate(&mut self) {
        unsafe {
            if self.loading || self.calculation.is_some() {
                return;
            }
            self.result = None;
            enabled(self.hwnd, APPLY_RESULT, false);
            caption(self.hwnd, SUMMARY, "");
            caption(self.hwnd, STATUS, "조건을 정한 뒤 최적화 계산을 누르세요.");
        }
    }
    unsafe fn read(&self) -> Result<Options, String> {
        unsafe {
            let class = send(control(self.hwnd, JOB), CB_GETCURSEL, 0, 0) as u32 + 1;
            let points = windows::text(control(self.hwnd, POINTS))
                .parse::<u32>()
                .map_err(|_| "포인트를 확인하세요.")?;
            if points > 1000000 {
                return Err("포인트는 0~1000000 범위로 입력하세요.".into());
            }
            let required_names = self
                .names
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    send(
                        control(self.hwnd, REQUIRED),
                        LVM_GETITEMSTATE,
                        *i,
                        LVIS_STATEIMAGEMASK as isize,
                    ) & LVIS_STATEIMAGEMASK as isize
                        == 2 << 12
                })
                .map(|(_, n)| n.clone())
                .collect();
            Ok(Options {
                class_id: class,
                available_points: points,
                auto_on_login: checked(self.hwnd, AUTO),
                required_names: Some(required_names),
                common_priority: self.priority.clone(),
                selected_node_ids: None,
            })
        }
    }
    unsafe fn command(&mut self, id: i32, event: u32) {
        unsafe {
            match id {
                JOB if event == CBN_SELCHANGE => {
                    self.fill_required(None);
                    self.invalidate()
                }
                POINTS if event == EN_CHANGE => self.invalidate(),
                ALL | NONE => {
                    self.loading = true;
                    for i in 0..self.names.len() {
                        let item = LVITEMW {
                            stateMask: LVIS_STATEIMAGEMASK,
                            state: if id == ALL { 2 << 12 } else { 1 << 12 },
                            ..std::mem::zeroed()
                        };
                        send(
                            control(self.hwnd, REQUIRED),
                            LVM_SETITEMSTATE,
                            i,
                            (&item as *const LVITEMW) as isize,
                        );
                    }
                    self.loading = false;
                    self.invalidate()
                }
                UP | DOWN => {
                    let i = send(control(self.hwnd, PRIORITY), LB_GETCURSEL, 0, 0);
                    let to = i + if id == UP { -1 } else { 1 };
                    if i >= 0 && (0..6).contains(&to) {
                        self.priority.swap(i as usize, to as usize);
                        self.fill_priority(to as usize);
                        self.invalidate()
                    }
                }
                CALCULATE => match self.read() {
                    Ok(options) => {
                        self.result = None;
                        caption(self.hwnd, SUMMARY, "");
                        self.calculation = Some(Calculation::start(self.db.clone(), options, 0));
                        caption(self.hwnd, STATUS, "연결 가능한 배치를 계산하고 있습니다…");
                        self.busy(true)
                    }
                    Err(e) => caption(self.hwnd, STATUS, &e),
                },
                CANCEL => {
                    self.calculation = None;
                    self.busy(false);
                    caption(
                        self.hwnd,
                        STATUS,
                        "계산을 취소했습니다. 기존 목표를 유지합니다.",
                    );
                }
                SAVE | APPLY_RESULT => {
                    let input = if id == SAVE {
                        self.read()
                    } else {
                        self.result
                            .as_ref()
                            .map(|(o, r)| {
                                let mut o = o.clone();
                                o.selected_node_ids = Some(r.node_ids.clone());
                                o.auto_on_login = checked(self.hwnd, AUTO);
                                o
                            })
                            .ok_or_else(|| "먼저 계산하세요.".to_string())
                    };
                    match input {
                        Ok(options) => {
                            let validation = Graph::for_class(&self.db, options.class_id)
                                .and_then(|g| g.prepare(&options));
                            if let Err(e) = validation {
                                caption(self.hwnd, STATUS, &e)
                            } else {
                                let ptr = Box::into_raw(Box::new(options));
                                if PostMessageW(self.owner, APPLY, 0, ptr as isize) == 0 {
                                    drop(Box::from_raw(ptr));
                                    caption(self.hwnd, STATUS, "설정을 전달하지 못했습니다.");
                                } else {
                                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                                }
                            }
                        }
                        Err(e) => caption(self.hwnd, STATUS, &e),
                    }
                }
                _ => {}
            }
        }
    }
}
pub unsafe fn poll(hwnd: HWND) {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dialog;
        if ptr.is_null() || (*ptr).dispatching {
            return;
        }
        (*ptr).dispatching = true;
        let d = &mut *ptr;
        if let Some(outcome) = d.calculation.as_ref().and_then(|c| c.take()) {
            d.calculation = None;
            match outcome.result {
                Ok(Some(result)) => {
                    caption(hwnd, SUMMARY, &describe(&d.db, &outcome.options, &result));
                    let label = if result.missing_required == 0 {
                        "계산 완료".to_string()
                    } else {
                        format!("임시 보드 · 체크한 칸 {}개 제외", result.missing_required)
                    };
                    caption(
                        hwnd,
                        STATUS,
                        &format!(
                            "{label} · {}/{}포인트",
                            result.used_points, outcome.options.available_points
                        ),
                    );
                    d.result = Some((outcome.options, result))
                }
                Ok(None) => caption(
                    hwnd,
                    STATUS,
                    "필수 노드와 연결 경로를 확보할 포인트가 부족합니다.",
                ),
                Err(e) => caption(hwnd, STATUS, &e),
            }
            d.busy(false);
            if d.closing {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        } else if let Some(c) = &d.calculation {
            caption(hwnd, STATUS, &c.progress().text);
        }
        (*ptr).dispatching = false;
    }
}
pub unsafe fn class_list_open(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.is_null() || IsWindow(hwnd) == 0 {
            return false;
        }
        let job = control(hwnd, JOB);
        !job.is_null() && send(job, CB_GETDROPPEDSTATE, 0, 0) != 0
    }
}
pub unsafe fn progress(hwnd: HWND) -> Option<Progress> {
    unsafe {
        if IsWindow(hwnd) == 0 {
            return None;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dialog;
        if ptr.is_null() {
            None
        } else {
            (*ptr).calculation.as_ref().map(|c| c.progress())
        }
    }
}
pub unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                (*(l as *const CREATESTRUCTW)).lpCreateParams as isize,
            );
        }
        if msg == WM_GETMINMAXINFO {
            let info = &mut *(l as *mut MINMAXINFO);
            let s = windows::scale(hwnd);
            info.ptMinTrackSize = POINT {
                x: (720. * s) as i32,
                y: (580. * s) as i32,
            };
            return 0;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dialog;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, w, l);
        }
        if msg == WM_NCDESTROY {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            return DefWindowProcW(hwnd, msg, w, l);
        }
        if (*ptr).dispatching {
            return DefWindowProcW(hwnd, msg, w, l);
        }
        (*ptr).dispatching = true;
        let d = &mut *ptr;
        let result = match msg {
            WM_COMMAND => {
                d.command((w & 0xffff) as i32, ((w >> 16) & 0xffff) as u32);
                Some(0)
            }
            WM_NOTIFY => {
                let header = &*(l as *const NMHDR);
                if header.idFrom == REQUIRED as usize && header.code == LVN_ITEMCHANGED {
                    let n = &*(l as *const NMLISTVIEW);
                    if (n.uOldState ^ n.uNewState) & LVIS_STATEIMAGEMASK != 0 {
                        d.invalidate()
                    }
                }
                if header.idFrom == REQUIRED as usize && header.code == NM_CLICK {
                    let item = &*(l as *const NMITEMACTIVATE);
                    if item.iItem >= 0 {
                        let list = control(hwnd, REQUIRED);
                        let mut hit = LVHITTESTINFO {
                            pt: item.ptAction,
                            ..std::mem::zeroed()
                        };
                        send(
                            list,
                            LVM_HITTEST,
                            0,
                            (&mut hit as *mut LVHITTESTINFO) as isize,
                        );
                        if hit.flags & LVHT_ONITEMSTATEICON == 0 {
                            let current = send(
                                list,
                                LVM_GETITEMSTATE,
                                item.iItem as usize,
                                LVIS_STATEIMAGEMASK as isize,
                            );
                            let state = LVITEMW {
                                stateMask: LVIS_STATEIMAGEMASK,
                                state: if current == 2 << 12 { 1 << 12 } else { 2 << 12 },
                                ..std::mem::zeroed()
                            };
                            send(
                                list,
                                LVM_SETITEMSTATE,
                                item.iItem as usize,
                                (&state as *const LVITEMW) as isize,
                            );
                            d.invalidate();
                        }
                    }
                }
                if header.idFrom == LINK as usize
                    && (header.code == NM_CLICK || header.code == NM_RETURN)
                {
                    ShellExecuteW(
                        hwnd,
                        wide("open").as_ptr(),
                        wide(optimizer::POST_URL).as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    );
                }
                Some(0)
            }
            WM_SIZE => {
                if !d.loading {
                    d.layout()
                }
                Some(0)
            }
            WM_CLOSE => {
                d.calculation = None;
                PostMessageW(hwnd, WM_APP + 1, 0, 0);
                Some(0)
            }
            WM_DPICHANGED => {
                d.update_font();
                let r = &*(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                d.layout();
                Some(0)
            }
            _ => None,
        };
        (*ptr).dispatching = false;
        if msg == WM_APP + 1 {
            DestroyWindow(hwnd);
            return 0;
        }
        result.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
    }
}
fn describe(db: &Database, options: &Options, result: &ResultSet) -> String {
    let mut text = format!(
        "{} · 사용 {} / 잔여 {}포인트\r\n",
        CLASS_NAMES[options.class_id as usize - 1],
        result.used_points,
        options.available_points - result.used_points
    );
    for (order, name) in BOARD_NAMES.iter().enumerate() {
        let nodes = result
            .node_ids
            .iter()
            .map(|id| &db.nodes[id])
            .filter(|n| n.board == optimizer::board_id(options.class_id, order as u32 + 1))
            .collect::<Vec<_>>();
        text.push_str(&format!(
            "{name}: {}포인트 · {}칸\r\n",
            nodes.iter().map(|n| n.cost).sum::<u32>(),
            nodes.iter().filter(|n| !n.auto_learn).count()
        ));
    }
    text.push_str("\r\n일반 노드 (우선순위순)\r\n");
    for (i, name) in options.common_priority.iter().enumerate() {
        text.push_str(&format!(
            "{}. {}: {}칸\r\n",
            i + 1,
            name,
            result.common_counts[i]
        ));
    }
    text.push_str("\r\n적용 효과\r\n");
    for effect in effects(result.node_ids.iter().map(|id| &db.nodes[id])) {
        text.push_str(&effect);
        text.push_str("\r\n")
    }
    text
}
fn effects<'a>(nodes: impl Iterator<Item = &'a daevanion_check::model::Node>) -> Vec<String> {
    let mut numeric = std::collections::BTreeMap::<(u8, String, bool), (i64, u32)>::new();
    let mut other = std::collections::BTreeMap::<(u8, String), (usize, u32)>::new();
    for node in nodes {
        if node.auto_learn {
            continue;
        }
        let kind = if node.kind == "SkillLevel" { 1 } else { 0 };
        let grade = match node.cost {
            4 => 0,
            3 => 1,
            2 => 2,
            1 => 3,
            _ => 4,
        };
        for description in &node.effects {
            let value = description.trim();
            if value.is_empty() {
                continue;
            }
            let percent = value.ends_with('%');
            let core = value.trim_end_matches('%');
            let number = core.rfind(['+', '-']).and_then(|at| {
                let (label, n) = core.split_at(at);
                let unsigned = &n[1..];
                let parts = unsigned.split('.').collect::<Vec<_>>();
                if parts.len() > 2
                    || parts
                        .iter()
                        .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
                {
                    return None;
                }
                let whole = parts[0].parse::<i64>().ok()?;
                let fraction = if parts.len() == 2 {
                    let mut f = parts[1].chars().take(6).collect::<String>();
                    while f.len() < 6 {
                        f.push('0')
                    }
                    f.parse::<i64>().ok()?
                } else {
                    0
                };
                Some((
                    label.trim().to_string(),
                    (whole * 1000000 + fraction) * if n.starts_with('-') { -1 } else { 1 },
                ))
            });
            if let Some((label, value)) = number {
                let e = numeric.entry((kind, label, percent)).or_insert((0, grade));
                e.0 += value;
                e.1 = e.1.min(grade)
            } else {
                let e = other
                    .entry((kind, description.clone()))
                    .or_insert((0, grade));
                e.0 += 1;
                e.1 = e.1.min(grade)
            }
        }
    }
    let mut output = vec![];
    for ((kind, label, percent), (value, grade)) in numeric {
        let unsigned = value.unsigned_abs();
        let mut number = format!("{}.{:06}", unsigned / 1000000, unsigned % 1000000);
        while number.ends_with('0') {
            number.pop();
        }
        if number.ends_with('.') {
            number.pop();
        }
        output.push((
            kind,
            grade,
            format!(
                "{label} {}{number}{}",
                if value >= 0 { "+" } else { "-" },
                if percent { "%" } else { "" }
            ),
        ));
    }
    for ((kind, text), (count, grade)) in other {
        output.push((
            kind,
            grade,
            if count > 1 {
                format!("{text} ×{count}")
            } else {
                text
            },
        ));
    }
    output.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then_with(|| unsafe { windows::locale_compare(&a.2, &b.2) })
    });
    output.into_iter().map(|(_, _, t)| t).collect()
}
