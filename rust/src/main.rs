// 字幕遮挡条 (Rust 版)：一条永远在最上面的黑条，拖到字幕上盖住它。
// 只直接调用 Windows 自带的接口，所以对方什么都不用安装，exe 只有几百 KB。
// 操作：拖 = 移动；右下角拖 = 改大小；右键 = 菜单；双击 = 暂时露出字幕；✕ 或 Esc = 关闭。
#![windows_subsystem = "windows"] // 不弹黑色命令行窗口

use std::fs;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TIMER_ID: usize = 1;

// 右键菜单里每一项的编号
const M_PEEK: usize = 1;
const M_SOLID: usize = 2;
const M_HALF: usize = 3;
const M_BLACK: usize = 4;
const M_GRAY: usize = 5;
const M_WHITE: usize = 6;
const M_RESET: usize = 7;
const M_QUIT: usize = 8;
const M_GUIDE: usize = 9;

/// 开发指南直接编进 exe 里
const GUIDE_HTML: &str = include_str!("../guide.html");

/// 程序记住的状态
struct State {
    color: u32,         // 条的颜色 (0x00BBGGRR)
    alpha: u8,          // 不透明度 0~255
    hover: bool,        // 鼠标是否在条上
    peek: bool,         // 是否处于「露出字幕」状态
    full: RECT,         // 露出字幕之前的位置和大小
    first_until: u32,   // 刚启动时显示说明，到这个时刻为止
    lang: u8,           // 0=中文 1=日语 2=英语
}

static STATE: Mutex<State> = Mutex::new(State {
    color: 0x000000,
    alpha: 255,
    hover: false,
    peek: false,
    full: RECT { left: 0, top: 0, right: 0, bottom: 0 },
    first_until: 0,
    lang: 2,
});

/// 按系统语言挑一句文字
fn t(key: &str, lang: u8) -> &'static str {
    let v: [&str; 3] = match key {
        "hint" => ["拖到字幕上　右下角拉大小　右键=设置　双击=露出字幕", "字幕の上へドラッグ　右下で大きさ　右クリック=設定　ダブルクリック=字幕を見る", "Drag over subtitles · resize at corner · right-click = menu · double-click = peek"],
        "peek" => ["字幕显示中，双击这里盖回去", "字幕を表示中。ダブルクリックで戻る", "Subtitles visible. Double-click to cover again"],
        "see" => ["露出字幕（双击）", "字幕を見る（ダブルクリック）", "Peek (double-click)"],
        "solid" => ["不透明", "不透明", "Solid"],
        "half" => ["半透明", "半透明", "Half transparent"],
        "black" => ["黑色", "黒", "Black"],
        "gray" => ["灰色", "グレー", "Gray"],
        "white" => ["白色", "白", "White"],
        "reset" => ["回到屏幕下方", "画面の下へ戻す", "Back to bottom"],
        "quit" => ["关闭（Esc）", "閉じる（Esc）", "Close (Esc)"],
        "guide" => ["开发指南（这个软件怎么做的）", "開発ガイド（このソフトの作り方）", "Developer guide (how it was made)"],
        _ => ["", "", ""],
    };
    v[lang as usize]
}

/// Windows 接口要 UTF-16 字符串，末尾带 0
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 设置文件放在 %APPDATA% 里
fn cfg_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("SubtitleBlockerRs.ini")
}

/// 读回上次的 位置,大小,颜色,不透明度
fn load() -> Option<[i64; 6]> {
    let text = fs::read_to_string(cfg_path()).ok()?;
    let mut out = [0i64; 6];
    let mut n = 0;
    for part in text.trim().split(',') {
        if n == 6 {
            return None;
        }
        out[n] = part.parse().ok()?;
        n += 1;
    }
    (n == 6).then_some(out)
}

unsafe fn save(hwnd: HWND) {
    let s = STATE.lock().unwrap();
    let mut r = s.full;
    if !s.peek {
        GetWindowRect(hwnd, &mut r);
    }
    let _ = fs::write(cfg_path(), format!("{},{},{},{},{},{}", r.left, r.top, r.right - r.left, r.bottom - r.top, s.color, s.alpha));
}

/// 默认位置：主屏幕下方居中，宽 62%
unsafe fn default_rect() -> RECT {
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let w = sw * 62 / 100;
    let h = (sh * 85 / 1000).max(70);
    let x = (sw - w) / 2;
    let y = sh * 80 / 100;
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// 上次的位置是否还在某个屏幕上（拔掉显示器后要回到默认位置）
unsafe fn on_screen(r: &RECT) -> bool {
    !MonitorFromRect(r, MONITOR_DEFAULTTONULL).is_null()
}

unsafe fn scale(hwnd: HWND, v: i32) -> i32 {
    v * windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd) as i32 / 96
}

unsafe fn apply_alpha(hwnd: HWND, a: u8) {
    SetLayeredWindowAttributes(hwnd, 0, a, LWA_ALPHA);
}

unsafe fn redraw(hwnd: HWND) {
    InvalidateRect(hwnd, null(), 1);
}

/// 画窗口内容
unsafe fn paint(hwnd: HWND) {
    let s = STATE.lock().unwrap();
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut r);

    let back = if s.peek { 0x222222 } else { s.color };
    let brush = CreateSolidBrush(back);
    FillRect(hdc, &r, brush);
    DeleteObject(brush);

    let first = GetTickCount_() < s.first_until;
    if s.peek || s.hover || first {
        let fg: u32 = if !s.peek && s.color == 0xFFFFFF { 0x222222 } else { 0xDDDDDD };
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, fg);
        let font = CreateFontW(-scale(hwnd, 13), 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide("Segoe UI").as_ptr());
        let old = SelectObject(hdc, font);

        let text = wide(if s.peek { t("peek", s.lang) } else { t("hint", s.lang) });
        let mut tr = RECT { left: r.left + 8, top: r.top, right: r.right - 36, bottom: r.bottom };
        DrawTextW(hdc, text.as_ptr(), -1, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        if !s.peek {
            // 右上角 ✕
            let x = wide("✕");
            let mut xr = close_rect(hwnd, &r);
            DrawTextW(hdc, x.as_ptr(), -1, &mut xr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            // 右下角三道斜线 = 可以拉大小
            let pen = CreatePen(PS_SOLID, 1, fg);
            let op = SelectObject(hdc, pen);
            for k in [6, 11, 16] {
                let k = scale(hwnd, k);
                MoveToEx(hdc, r.right - k, r.bottom - 2, null_mut());
                LineTo(hdc, r.right - 2, r.bottom - k);
            }
            SelectObject(hdc, op);
            DeleteObject(pen);
        }
        SelectObject(hdc, old);
        DeleteObject(font);
    }
    EndPaint(hwnd, &ps);
}

#[allow(non_snake_case)]
unsafe fn GetTickCount_() -> u32 {
    extern "system" {
        fn GetTickCount() -> u32;
    }
    GetTickCount()
}

unsafe fn close_rect(hwnd: HWND, client: &RECT) -> RECT {
    let w = scale(hwnd, 32);
    let h = scale(hwnd, 28).min(client.bottom);
    RECT { left: client.right - w, top: 0, right: client.right, bottom: h }
}

/// 双击：缩成小条让字幕露出来；再双击回到原来的地方
unsafe fn toggle_peek(hwnd: HWND) {
    let (peek, full, alpha) = {
        let mut s = STATE.lock().unwrap();
        if !s.peek {
            GetWindowRect(hwnd, &mut s.full);
        }
        s.peek = !s.peek;
        (s.peek, s.full, s.alpha)
    };
    if peek {
        let w = (full.right - full.left).min(scale(hwnd, 420));
        let h = scale(hwnd, 30);
        let x = full.left + (full.right - full.left - w) / 2;
        let y = (full.top - h - 6).max(0);
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, 0);
        apply_alpha(hwnd, 190);
    } else {
        SetWindowPos(hwnd, HWND_TOPMOST, full.left, full.top, full.right - full.left, full.bottom - full.top, 0);
        apply_alpha(hwnd, alpha);
    }
    redraw(hwnd);
}

unsafe fn show_menu(hwnd: HWND, x: i32, y: i32) {
    let lang = STATE.lock().unwrap().lang;
    let menu = CreatePopupMenu();
    let add = |id: usize, key: &str| {
        AppendMenuW(menu, MF_STRING, id, wide(t(key, lang)).as_ptr());
    };
    let line = || {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
    };
    add(M_PEEK, "see");
    line();
    add(M_SOLID, "solid");
    add(M_HALF, "half");
    line();
    add(M_BLACK, "black");
    add(M_GRAY, "gray");
    add(M_WHITE, "white");
    line();
    add(M_RESET, "reset");
    add(M_GUIDE, "guide");
    add(M_QUIT, "quit");
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, hwnd, null()) as usize;
    DestroyMenu(menu);
    run_menu(hwnd, cmd);
}

unsafe fn run_menu(hwnd: HWND, cmd: usize) {
    if cmd == 0 {
        return;
    }
    if cmd == M_QUIT {
        DestroyWindow(hwnd);
        return;
    }
    if cmd == M_GUIDE {
        if !STATE.lock().unwrap().peek {
            toggle_peek(hwnd); // 先让开，不挡住网页
        }
        open_guide();
        return;
    }
    if STATE.lock().unwrap().peek {
        toggle_peek(hwnd);
        if cmd == M_PEEK {
            return;
        }
    }
    match cmd {
        M_PEEK => return toggle_peek(hwnd),
        M_RESET => {
            let r = default_rect();
            SetWindowPos(hwnd, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, 0);
        }
        _ => {
            let mut s = STATE.lock().unwrap();
            match cmd {
                M_SOLID => s.alpha = 255,
                M_HALF => s.alpha = 205,
                M_BLACK => s.color = 0x000000,
                M_GRAY => s.color = 0x555555,
                M_WHITE => s.color = 0xFFFFFF,
                _ => {}
            }
        }
    }
    let a = STATE.lock().unwrap().alpha;
    apply_alpha(hwnd, a);
    save(hwnd);
    redraw(hwnd);
}

/// 把开发指南写到临时文件夹，用默认浏览器打开
unsafe fn open_guide() {
    let page = std::env::temp_dir().join("SubtitleBlocker_rust_guide.html");
    if fs::write(&page, GUIDE_HTML).is_ok() {
        let p = wide(&page.to_string_lossy());
        ShellExecuteW(null_mut(), wide("open").as_ptr(), p.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

/// Windows 发给窗口的所有消息都到这里
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let px = (lp & 0xFFFF) as i16 as i32; // 鼠标的屏幕坐标
    let py = ((lp >> 16) & 0xFFFF) as i16 as i32;
    match msg {
        // 返回 0 = 整个窗口都是内容区，不画边框和标题栏
        WM_NCCALCSIZE if wp != 0 => 0,
        // 告诉 Windows 鼠标在哪一块：标题栏(可拖动) / 右下角(改大小) / 内容区(点 ✕)
        WM_NCHITTEST => {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            if STATE.lock().unwrap().peek {
                return HTCAPTION as LRESULT;
            }
            let (x, y) = (px - r.left, py - r.top);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let grip = scale(hwnd, 26);
            if x > w - scale(hwnd, 32) && y < scale(hwnd, 28).min(h - scale(hwnd, 10)) {
                HTCLIENT as LRESULT
            } else if x > w - grip && y > h - grip {
                HTBOTTOMRIGHT as LRESULT
            } else {
                HTCAPTION as LRESULT
            }
        }
        WM_LBUTTONUP => {
            DestroyWindow(hwnd);
            0
        }
        WM_NCLBUTTONDBLCLK => {
            toggle_peek(hwnd);
            0
        }
        WM_NCRBUTTONUP => {
            show_menu(hwnd, px, py);
            0
        }
        WM_KEYDOWN if wp == VK_ESCAPE as usize => {
            DestroyWindow(hwnd);
            0
        }
        WM_GETMINMAXINFO => {
            let info = lp as *mut MINMAXINFO;
            let peek = STATE.try_lock().map(|s| s.peek).unwrap_or(false);
            (*info).ptMinTrackSize = POINT { x: if peek { 60 } else { 160 }, y: 24 };
            0
        }
        WM_SIZE => {
            redraw(hwnd);
            0
        }
        // 拖动/缩放结束时记住位置
        WM_EXITSIZEMOVE => {
            save(hwnd);
            0
        }
        // 每 200 毫秒看一次鼠标在不在条上；顺便再置顶一次(防止被全屏播放器盖住)
        WM_TIMER => {
            let mut p: POINT = std::mem::zeroed();
            let mut r: RECT = std::mem::zeroed();
            GetCursorPos(&mut p);
            GetWindowRect(hwnd, &mut r);
            let over = PtInRect(&r, p) != 0;
            let changed = {
                let mut s = STATE.lock().unwrap();
                let first_end = s.first_until != 0 && GetTickCount_() >= s.first_until;
                if first_end {
                    s.first_until = 0;
                }
                let c = over != s.hover || first_end;
                s.hover = over;
                c
            };
            if changed {
                redraw(hwnd);
            }
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            0
        }
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_DESTROY => {
            save(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(null());
        let class = wide("SubtitleBlockerWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: LoadIconW(inst, 1 as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_SIZEALL),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);

        let saved = load();
        let mut rect = default_rect();
        {
            let mut s = STATE.lock().unwrap();
            // 主语言编号: 0x04=中文, 0x11=日语
            s.lang = match GetUserDefaultUILanguage() & 0x3FF {
                0x04 => 0,
                0x11 => 1,
                _ => 2,
            };
            if let Some(v) = saved {
                let r = RECT { left: v[0] as i32, top: v[1] as i32, right: (v[0] + v[2]) as i32, bottom: (v[1] + v[3]) as i32 };
                if on_screen(&r) {
                    rect = r;
                }
                s.color = v[4] as u32;
                s.alpha = v[5].clamp(60, 255) as u8;
            } else {
                s.first_until = GetTickCount_() + 9000;
            }
        }

        let title = wide("Subtitle Blocker");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_APPWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_THICKFRAME,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let a = STATE.lock().unwrap().alpha;
        apply_alpha(hwnd, a);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, TIMER_ID, 200, None);

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
