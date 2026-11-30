use crate::{
    dialog,
    drawing::{self, Surface, wide},
};
use daevanion_check::{
    calculation::Calculation,
    capture::{NpcapConfig, Runner},
    model::{self, Database},
    optimizer::{self, BOARD_NAMES, Options, ResultSet},
    receiver::Receiver,
    settings::Settings,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
pub const APPLY: u32 = WM_APP + 21;
const TRAY: u32 = WM_APP + 17;
pub struct App {
    pub hwnd: HWND,
    pub db: Arc<Database>,
    pub settings: Settings,
    root: PathBuf,
    shared: Arc<Mutex<Receiver>>,
    status: Arc<Mutex<String>>,
    runner: Option<Runner>,
    board: HWND,
    form: HWND,
    tray: NOTIFYICONDATAW,
    icon: HICON,
    pub font: HFONT,
    pub font_name: Vec<u16>,
    frame_surface: Option<Surface>,
    board_surface: Option<Surface>,
    frame_key: Option<(i32, i32, u32, String)>,
    region_key: Option<(i32, i32, u32)>,
    board_key: Option<(i32, i32, u32, u64, u64, u32)>,
    targets: BTreeMap<u32, BTreeSet<u32>>,
    target_options: Option<Options>,
    target_revision: u64,
    observed_session: u64,
    preference_revision: u64,
    auto_key: Option<String>,
    automatic: Option<Calculation>,
    calculation_status: String,
    target_error: String,
    pub dispatching: bool,
    ready: bool,
    exiting: bool,
    taskbar: u32,
}
pub unsafe fn scale(hwnd: HWND) -> f64 {
    unsafe {
        let dpi = if hwnd.is_null() {
            GetDpiForSystem()
        } else {
            GetDpiForWindow(hwnd)
        };
        if dpi == 0 { 1. } else { dpi as f64 / 96. }
    }
}
pub unsafe fn rect(hwnd: HWND) -> RECT {
    unsafe {
        let mut r = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        r
    }
}
pub unsafe fn client(hwnd: HWND) -> RECT {
    unsafe {
        let mut r = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        r
    }
}
pub unsafe fn set_text(hwnd: HWND, text: &str) {
    unsafe {
        SetWindowTextW(hwnd, wide(text).as_ptr());
    }
}
pub unsafe fn text(hwnd: HWND) -> String {
    unsafe {
        let mut value = vec![0u16; GetWindowTextLengthW(hwnd) as usize + 1];
        let n = GetWindowTextW(hwnd, value.as_mut_ptr(), value.len() as i32);
        String::from_utf16_lossy(&value[..n as usize])
    }
}
pub unsafe fn message(hwnd: HWND, text: &str, title: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            wide(title).as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
pub unsafe fn locale_compare(a: &str, b: &str) -> std::cmp::Ordering {
    unsafe {
        use windows_sys::Win32::Globalization::CompareStringEx;
        let a = wide(a);
        let b = wide(b);
        let n = CompareStringEx(
            wide("ko-KR").as_ptr(),
            0,
            a.as_ptr(),
            a.len() as i32 - 1,
            b.as_ptr(),
            b.len() as i32 - 1,
            null(),
            null(),
            0,
        );
        (n - 2).cmp(&0)
    }
}
pub unsafe fn run() {
    unsafe {
        let root = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_owned()))
            .unwrap_or_default();
        std::panic::set_hook(Box::new({
            let root = root.clone();
            move |info| {
                let _ = std::fs::write(root.join("error.log"), info.to_string());
            }
        }));
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _gdiplus = match drawing::GdiPlus::new() {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::write(root.join("error.log"), e);
                return;
            }
        };
        let controls = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_LISTVIEW_CLASSES | ICC_UPDOWN_CLASS | ICC_LINK_CLASS,
        };
        InitCommonControlsEx(&controls);
        let instance = GetModuleHandleW(null());
        let classes: [(&str, WNDPROC); 3] = [
            ("DaevanionFrame", Some(frame_proc)),
            ("DaevanionBoard", Some(board_proc)),
            ("DaevanionOptimization", Some(dialog::procedure)),
        ];
        for (name, proc) in classes {
            let class_name = wide(name);
            let class = WNDCLASSW {
                lpfnWndProc: proc,
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: if name == "DaevanionOptimization" {
                    (COLOR_BTNFACE + 1) as HBRUSH
                } else {
                    null_mut()
                },
                ..std::mem::zeroed()
            };
            RegisterClassW(&class);
        }
        let settings = Settings::load(&root);
        let mut metrics: NONCLIENTMETRICSW = std::mem::zeroed();
        metrics.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            (&mut metrics as *mut NONCLIENTMETRICSW).cast(),
            0,
        );
        let font = CreateFontIndirectW(&metrics.lfMessageFont);
        let font_name = metrics.lfMessageFont.lfFaceName.to_vec();
        let mut app = Box::new(App::new(root, settings, font, font_name));
        let s = scale(null_mut());
        let pos = app.settings.position.unwrap_or([120. / s, 120. / s]);
        let app_ptr = &mut *app as *mut App;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            wide("DaevanionFrame").as_ptr(),
            wide("Daevanion Check").as_ptr(),
            WS_POPUP | WS_THICKFRAME,
            (pos[0] * s).round() as i32,
            (pos[1] * s).round() as i32,
            (app.settings.size[0] * s).round() as i32,
            (app.settings.size[1] * s).round() as i32,
            null_mut(),
            null_mut(),
            instance,
            app_ptr.cast(),
        );
        app.hwnd = hwnd;
        if hwnd.is_null() {
            app.log("프레임 생성 실패");
            return;
        }
        app.board = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            wide("DaevanionBoard").as_ptr(),
            wide("Daevanion Check Board").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        if app.board.is_null() {
            app.log(&format!(
                "보드 창 생성 실패: {}",
                std::io::Error::last_os_error()
            ));
            DestroyWindow(hwnd);
            return;
        }
        if let Err(error) = app.add_tray() {
            app.log(&error);
            DestroyWindow(hwnd);
            return;
        }
        app.ready = true;
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        ShowWindow(app.board, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, 1, 60, None);
        app.start_capture();
        app.dispatching = true;
        app.tick();
        app.dispatching = false;
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !app.form.is_null()
                && IsWindow(app.form) != 0
                && IsDialogMessageW(app.form, &msg) != 0
            {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        app.ready = false;
        app.automatic = None;
        app.runner = None;
        if !app.form.is_null() && IsWindow(app.form) != 0 {
            DestroyWindow(app.form);
        }
        Shell_NotifyIconW(NIM_DELETE, &app.tray);
        if !app.board.is_null() {
            DestroyWindow(app.board);
        }
        if !app.icon.is_null() {
            DestroyIcon(app.icon);
        }
        DeleteObject(app.font);
    }
}
impl App {
    unsafe fn new(root: PathBuf, settings: Settings, font: HFONT, font_name: Vec<u16>) -> Self {
        unsafe {
            Self {
                hwnd: null_mut(),
                db: Arc::new(Database::embedded()),
                settings,
                root,
                shared: Arc::new(Mutex::new(Receiver::default())),
                status: Arc::new(Mutex::new("Npcap 자동 연결 중…".into())),
                runner: None,
                board: null_mut(),
                form: null_mut(),
                tray: std::mem::zeroed(),
                icon: null_mut(),
                font,
                font_name,
                frame_surface: None,
                board_surface: None,
                frame_key: None,
                region_key: None,
                board_key: None,
                targets: BTreeMap::new(),
                target_options: None,
                target_revision: 0,
                observed_session: u64::MAX,
                preference_revision: 0,
                auto_key: None,
                automatic: None,
                calculation_status: "로그인 직업·총 포인트 대기".into(),
                target_error: String::new(),
                dispatching: false,
                ready: false,
                exiting: false,
                taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            }
        }
    }

    fn log(&self, text: &str) {
        let _ = std::fs::write(self.root.join("error.log"), text);
    }
    fn start_capture(&mut self) {
        let db = self.db.clone();
        let shared = self.shared.clone();
        let status = self.status.clone();
        self.runner = Some(Runner::start_with_config(
            String::new(),
            NpcapConfig::default(),
            move |p, l, t| {
                shared.lock().unwrap().ingest(p, l, t, &db);
            },
            move |s| {
                *status.lock().unwrap() = s;
            },
        ));
    }
    pub unsafe fn save(&mut self) -> Result<(), String> {
        unsafe {
            let r = rect(self.hwnd);
            let s = scale(self.hwnd);
            self.settings.size = [(r.right - r.left) as f64 / s, (r.bottom - r.top) as f64 / s];
            self.settings.position = Some([r.left as f64 / s, r.top as f64 / s]);
            std::fs::write(
                self.root.join("settings.json"),
                serde_json::to_vec(&self.settings).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
        }
    }
    fn key(&self, state: &model::State) -> Option<String> {
        state.class_id.zip(state.login.as_ref()).map(|(c, l)| {
            format!(
                "{}:{c}:{}:{}",
                state.session, l.total_points, self.preference_revision
            )
        })
    }
    unsafe fn tick(&mut self) {
        unsafe {
            if !self.ready {
                return;
            }
            if !self.form.is_null() {
                if IsWindow(self.form) != 0 {
                    dialog::poll(self.form)
                } else {
                    self.form = null_mut()
                }
            }
            let state = self.shared.lock().unwrap().state.clone();
            if self.observed_session != state.session {
                self.observed_session = state.session;
                self.automatic = None;
                self.auto_key = None;
                self.targets.clear();
                self.target_options = None;
                self.target_revision += 1;
                self.target_error.clear();
                self.calculation_status = "로그인 직업·총 포인트 대기".into();
            }
            if self.settings.auto_optimize {
                let key = self.key(&state);
                if key.is_some() && key != self.auto_key {
                    self.auto_key = key;
                    self.targets.clear();
                    self.target_options = None;
                    self.target_revision += 1;
                    self.target_error.clear();
                    let mut o = self.settings.for_class(state.class_id.unwrap());
                    o.available_points = state.login.as_ref().unwrap().total_points;
                    self.calculation_status =
                        format!("자동 계산 중 · {}포인트", o.available_points);
                    self.automatic = Some(Calculation::start(self.db.clone(), o, state.session));
                }
                let outcome = self.automatic.as_ref().and_then(|c| c.take());
                if let Some(outcome) = outcome {
                    self.automatic = None;
                    let current = self.shared.lock().unwrap().state.clone();
                    if outcome.session == current.session
                        && current.class_id == Some(outcome.options.class_id)
                        && current
                            .login
                            .as_ref()
                            .is_some_and(|l| l.total_points == outcome.options.available_points)
                    {
                        match outcome.result {
                            Ok(Some(result)) => {
                                self.set_targets(&outcome.options, &result);
                                self.calculation_status = format!(
                                    "자동 목표 · {}/{}포인트",
                                    result.used_points, outcome.options.available_points
                                )
                            }
                            Ok(None) => {
                                self.target_error="필수 노드의 연결 경로를 확보할 포인트가 부족합니다. 최적화 설정을 조정하세요.".into();
                                self.calculation_status = "자동 계산 보류".into()
                            }
                            Err(e) => {
                                self.target_error = e;
                                self.calculation_status = "자동 계산 보류".into()
                            }
                        }
                    }
                }
            }
            if let Err(e) = self.refresh(&state) {
                self.log(&e)
            }
        }
    }
    fn set_targets(&mut self, options: &Options, result: &ResultSet) {
        self.targets.clear();
        for order in 1..=5 {
            let board = optimizer::board_id(options.class_id, order);
            self.targets.insert(
                board,
                result
                    .node_ids
                    .iter()
                    .copied()
                    .filter(|id| self.db.nodes[id].board == board)
                    .collect(),
            );
        }
        self.target_options = Some(options.clone());
        self.target_revision += 1;
        self.target_error.clear();
    }
    pub unsafe fn apply(&mut self, mut options: Options) -> Result<(), String> {
        unsafe {
            let graph = optimizer::Graph::for_class(&self.db, options.class_id)?;
            let mut validation = options.clone();
            validation.available_points = 1000000;
            graph.prepare(&validation)?;
            if let Some(ids) = &options.selected_node_ids {
                let ids = ids.iter().copied().collect::<BTreeSet<_>>();
                if ids.len() != options.selected_node_ids.as_ref().unwrap().len() {
                    return Err("계산된 목표에 중복된 칸이 있습니다.".into());
                }
                let selected = graph
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| ids.contains(&n.id))
                    .map(|(i, _)| i)
                    .collect::<BTreeSet<_>>();
                if selected.len() != ids.len() {
                    return Err("계산된 목표의 직업 또는 노드가 다릅니다.".into());
                }
                let required = graph.prepare(&options)?;
                let cost = graph.verify(&selected, options.available_points as usize, &required)?;
                self.set_targets(
                    &options,
                    &ResultSet {
                        node_ids: ids.into_iter().collect(),
                        used_points: cost as u32,
                        common_counts: vec![],
                    },
                );
                self.calculation_status =
                    format!("수동 계산 목표 적용 · {}포인트", options.available_points);
            } else {
                self.targets.clear();
                self.target_options = None;
                self.target_revision += 1;
                self.calculation_status = "설정 저장 · 로그인 직업·총 포인트 대기".into();
            }
            self.automatic = None;
            self.preference_revision += 1;
            self.settings.auto_optimize = options.auto_on_login;
            let had_result = options.selected_node_ids.is_some();
            options.selected_node_ids = None;
            self.settings.optimization = Some(options.clone());
            self.settings
                .optimization_profiles
                .insert(options.class_id.to_string(), options);
            let state = self.shared.lock().unwrap().state.clone();
            self.observed_session = state.session;
            self.auto_key = if had_result { self.key(&state) } else { None };
            self.save()?;
            self.tick();
            Ok(())
        }
    }
    unsafe fn open_form(&mut self) {
        unsafe {
            if !self.form.is_null() && IsWindow(self.form) != 0 {
                SetForegroundWindow(self.form);
                return;
            }
            let state = self.shared.lock().unwrap().state.clone();
            let job = state
                .class_id
                .or_else(|| self.settings.optimization.as_ref().map(|o| o.class_id))
                .unwrap_or(1)
                .clamp(1, 9);
            let options = self.settings.for_class(job);
            self.form = dialog::create(
                self.hwnd,
                self.db.clone(),
                options,
                state.login.as_ref().map(|l| l.total_points),
                self.font,
            );
        }
    }
    unsafe fn add_tray(&mut self) -> Result<(), String> {
        unsafe {
            if self.icon.is_null() {
                let mut pixels = vec![0u8; 32 * 32 * 4];
                for y in 3..29 {
                    for x in 3..29 {
                        let at = (y * 32 + x) * 4;
                        pixels[at..at + 4].copy_from_slice(&[112, 25, 25, 255]);
                    }
                }
                for y in (4..28).step_by(7) {
                    for x in (4..28).step_by(7) {
                        if (x / 7 + y / 7) % 2 == 0 {
                            for yy in y..y + 4 {
                                for xx in x..x + 4 {
                                    let at = (yy * 32 + xx) * 4;
                                    pixels[at..at + 4].copy_from_slice(&[255, 191, 0, 255]);
                                }
                            }
                        }
                    }
                }
                let bitmap = CreateBitmap(32, 32, 1, 32, pixels.as_ptr().cast());
                let mask = CreateBitmap(32, 32, 1, 1, vec![0u8; 128].as_ptr().cast());
                let info = ICONINFO {
                    fIcon: 1,
                    xHotspot: 0,
                    yHotspot: 0,
                    hbmMask: mask,
                    hbmColor: bitmap,
                };
                self.icon = CreateIconIndirect(&info);
                DeleteObject(bitmap);
                DeleteObject(mask);
            }
            self.tray = std::mem::zeroed();
            self.tray.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            self.tray.hWnd = self.hwnd;
            self.tray.uID = 1;
            self.tray.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            self.tray.uCallbackMessage = TRAY;
            self.tray.hIcon = self.icon;
            let tip = wide("Daevanion Check");
            self.tray.szTip[..tip.len()].copy_from_slice(&tip);
            if Shell_NotifyIconW(NIM_ADD, &self.tray) == 0 {
                return Err(format!(
                    "트레이 생성 실패: {} (icon={:?}, size={})",
                    std::io::Error::last_os_error(),
                    self.icon,
                    self.tray.cbSize
                ));
            }
            Ok(())
        }
    }
    unsafe fn tooltip(&mut self, text: &str) {
        unsafe {
            let tip = text
                .encode_utf16()
                .take(120)
                .chain(Some(0))
                .collect::<Vec<_>>();
            let mut value = [0; 128];
            value[..tip.len()].copy_from_slice(&tip);
            if self.tray.szTip == value {
                return;
            }
            self.tray.szTip = value;
            self.tray.uFlags = NIF_TIP;
            Shell_NotifyIconW(NIM_MODIFY, &self.tray);
        }
    }
    unsafe fn menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            for (i, name) in BOARD_NAMES.iter().enumerate() {
                AppendMenuW(
                    menu,
                    MF_STRING
                        | if self.settings.board_order == i as u32 + 1 {
                            MF_CHECKED
                        } else {
                            0
                        },
                    i + 1,
                    wide(name).as_ptr(),
                );
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            for (id, name) in [
                (10, "최적화 계산…"),
                (11, "자동 목표 다시 계산"),
                (12, "라이선스"),
            ] {
                AppendMenuW(menu, MF_STRING, id, wide(name).as_ptr());
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 13, wide("종료").as_ptr());
            let mut point = std::mem::zeroed();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.hwnd);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            match id {
                1..=5 => {
                    self.settings.board_order = id as u32;
                    self.tick()
                }
                10 => self.open_form(),
                11 => {
                    self.auto_key = None;
                    self.tick()
                }
                12 => message(
                    self.hwnd,
                    &format!(
                        "Daevanion Check — 0BSD\n\n최적화 알고리즘 원문 (마몽[바바])\n{}\n원저장소: 출처 표기 없이 수정 및 재배포 가능\n\n외부 라이브러리·클라이언트 데이터의 권리는 각 권리자에게 있습니다.\n\n{}",
                        optimizer::POST_URL,
                        include_str!("../LICENSE.txt")
                    ),
                    "Daevanion Check 라이선스",
                ),
                13 => {
                    self.exiting = true;
                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
        }
    }
    unsafe fn refresh(&mut self, state: &model::State) -> Result<(), String> {
        unsafe {
            // Leave transient combo popups and their owner/sibling window order alone.
            // The first tick after selection renders the latest received state.
            if dialog::class_list_open(self.form) {
                return Ok(());
            }
            let bounds = rect(self.hwnd);
            let c = client(self.hwnd);
            let (w, h) = (c.right, c.bottom);
            let s = scale(self.hwnd);
            let edge = (5. * s).ceil() as i32;
            let top = (16. * s).ceil() as i32;
            if w <= edge * 2 || h <= top + edge {
                return Ok(());
            }
            let sk = (s as f32).to_bits();
            if self.region_key != Some((w, h, sk)) {
                let region = CreateRectRgn(0, 0, w, h);
                let hole = CreateRectRgn(edge, top, w - edge, h - edge);
                CombineRgn(region, region, hole, RGN_DIFF);
                DeleteObject(hole);
                SetWindowRgn(self.hwnd, region, 0);
                self.region_key = Some((w, h, sk));
            }
            let progress = if !self.form.is_null() {
                dialog::progress(self.form)
            } else {
                None
            }
            .or_else(|| self.automatic.as_ref().map(|c| c.progress()));
            let name = BOARD_NAMES[self.settings.board_order as usize - 1];
            let caption = progress
                .as_ref()
                .map(|p| p.text.clone())
                .unwrap_or_else(|| format!("현재 보드: {name}"));
            let frame_key = (w, h, sk, caption.clone());
            if self.frame_key.as_ref() != Some(&frame_key) {
                if self
                    .frame_surface
                    .as_ref()
                    .is_none_or(|f| f.width != w || f.height != h)
                {
                    self.frame_surface = Some(Surface::new(w, h)?)
                }
                let surface = self.frame_surface.as_ref().unwrap();
                drawing::frame(
                    surface,
                    top,
                    edge,
                    &caption,
                    progress.as_ref(),
                    &self.font_name,
                );
                surface.present(self.hwnd, bounds.left, bounds.top)?;
                self.frame_key = Some(frame_key);
            }
            let class = state
                .class_id
                .or_else(|| self.target_options.as_ref().map(|o| o.class_id))
                .unwrap_or(4);
            let board = optimizer::board_id(class, self.settings.board_order);
            let bw = w - edge * 2;
            let bh = h - top - edge;
            let key = (bw, bh, board, state.version, self.target_revision, sk);
            if self.board_key != Some(key) {
                if self
                    .board_surface
                    .as_ref()
                    .is_none_or(|f| f.width != bw || f.height != bh)
                {
                    self.board_surface = Some(Surface::new(bw, bh)?)
                }
                let cells = self.db.grids[&board]
                    .iter()
                    .map(|id| {
                        let n = &self.db.nodes[id];
                        daevanion_check::board_pixels::Cell {
                            row: n.row,
                            col: n.col,
                            mark: model::mark(
                                *id,
                                state.boards.get(&board),
                                self.targets.get(&board),
                            ),
                        }
                    })
                    .collect::<Vec<_>>();
                let pixels = daevanion_check::board_pixels::render(
                    bw as usize,
                    bh as usize,
                    s as f32,
                    &cells,
                );
                let surface = self.board_surface.as_ref().unwrap();
                surface.copy(&pixels);
                surface.present(self.board, bounds.left + edge, bounds.top + top)?;
                self.board_key = Some(key);
            } else {
                let current = rect(self.board);
                if current.left != bounds.left + edge
                    || current.top != bounds.top + top
                    || current.right - current.left != bw
                    || current.bottom - current.top != bh
                {
                    SetWindowPos(
                        self.board,
                        null_mut(),
                        bounds.left + edge,
                        bounds.top + top,
                        bw,
                        bh,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                if IsWindowVisible(self.board) == 0 {
                    ShowWindow(self.board, SW_SHOWNOACTIVATE);
                }
            }
            let status = if !self.target_error.is_empty() {
                self.target_error.clone()
            } else {
                format!(
                    "{}\n{}",
                    self.calculation_status,
                    if !state.last_message.is_empty() {
                        state.last_message.clone()
                    } else {
                        self.status.lock().unwrap().clone()
                    }
                )
            };
            self.tooltip(&format!(
                "Daevanion Check · {name} · {}\n{status}",
                if self
                    .target_options
                    .as_ref()
                    .is_some_and(|o| o.class_id == class)
                {
                    "계산 목표"
                } else {
                    "목표 대기"
                }
            ));
            Ok(())
        }
    }
}
unsafe extern "system" fn board_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as isize,
            WM_NCCALCSIZE => 0,
            WM_ERASEBKGND => 1,
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
unsafe extern "system" fn frame_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        if msg == WM_NCCREATE {
            let create = &*(l as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        match msg {
            WM_NCCALCSIZE => return 0,
            WM_ERASEBKGND => return 1,
            WM_NCHITTEST => {
                let r = rect(hwnd);
                let c = client(hwnd);
                let x = (l as u16 as i16) as i32 - r.left;
                let y = ((l >> 16) as u16 as i16) as i32 - r.top;
                let s = scale(hwnd);
                let edge = (5. * s).ceil() as i32;
                let top = (16. * s).ceil() as i32;
                let (left, right, up, down) = (
                    x < edge,
                    x >= c.right - edge,
                    y < edge,
                    y >= c.bottom - edge,
                );
                return (if up {
                    if left {
                        HTTOPLEFT
                    } else if right {
                        HTTOPRIGHT
                    } else {
                        HTTOP
                    }
                } else if down {
                    if left {
                        HTBOTTOMLEFT
                    } else if right {
                        HTBOTTOMRIGHT
                    } else {
                        HTBOTTOM
                    }
                } else if left {
                    HTLEFT
                } else if right {
                    HTRIGHT
                } else if y < top {
                    HTCAPTION
                } else {
                    HTTRANSPARENT as u32
                }) as i32 as isize;
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(l as *mut MINMAXINFO);
                let min = (180. * scale(hwnd)) as i32;
                info.ptMinTrackSize = POINT { x: min, y: min };
                return 0;
            }
            _ => {}
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, w, l);
        }
        if (*ptr).dispatching {
            return DefWindowProcW(hwnd, msg, w, l);
        }
        (*ptr).dispatching = true;
        let app = &mut *ptr;
        let result = match msg {
            WM_TIMER | WM_MOVE | WM_SIZE => {
                app.tick();
                Some(0)
            }
            TRAY if l as u32 == WM_RBUTTONUP || l as u32 == WM_CONTEXTMENU => {
                app.menu();
                Some(0)
            }
            APPLY => {
                let options = *Box::from_raw(l as *mut Options);
                if let Err(e) = app.apply(options) {
                    message(hwnd, &e, "최적화 설정");
                }
                Some(0)
            }
            WM_CLOSE => {
                if app.exiting {
                    if let Err(e) = app.save() {
                        app.log(&e)
                    }
                    DestroyWindow(hwnd);
                }
                Some(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                Some(0)
            }
            WM_DPICHANGED => {
                let r = &*(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                app.region_key = None;
                app.tick();
                Some(0)
            }
            _ if msg == app.taskbar => {
                if let Err(e) = app.add_tray() {
                    app.log(&e);
                    app.exiting = true;
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
                Some(0)
            }
            _ => None,
        };
        (*ptr).dispatching = false;
        result.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
    }
}
