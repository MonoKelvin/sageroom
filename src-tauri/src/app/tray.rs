use std::{
    sync::{Mutex, OnceLock},
    time::Duration,
};

use tauri::{
    AppHandle, Manager, PhysicalPosition, Rect, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    image::Image,
    tray::{MouseButton, MouseButtonState, TrayIconEvent},
};
use tokio_util::sync::CancellationToken;

use crate::{app::state::AppState, domain::contracts::TraySyncState};

pub const POPUP_LABEL: &str = "tray_popup";
pub const TRAY_ID: &str = "sageroom";
const POPUP_WIDTH: f64 = 260.0;
/// 与 tray.css 的尺寸一一对应：面板 padding 8 + 边框 1（每侧共 9），
/// 列表项固定 52，项间距 2。窗口高度必须精确匹配，否则会出现无谓滚动条或空白。
const PANEL_INSET: f64 = 9.0;
const ITEM_HEIGHT: f64 = 52.0;
const ITEM_GAP: f64 = 2.0;
/// 超过 3 条才让列表内部滚动；少于 3 条则按实际条数收缩窗口。
const MAX_VISIBLE_ITEMS: u32 = 3;
const MIN_POPUP_HEIGHT: f64 = PANEL_INSET * 2.0 + ITEM_HEIGHT;
/// 面板下沿与任务栏上沿的留白；面板固定在工作区底部，不跟随鼠标。
const TASKBAR_GAP: f64 = 8.0;
/// 单帧停留时长：一亮一灭为 1.2s。再快会显得焦躁，再慢就注意不到了。
const FLASH_INTERVAL: Duration = Duration::from_millis(600);
const ANCHOR_RADIUS: f64 = 90.0;

#[derive(Default)]
struct Inner {
    flashing: bool,
    conversation_count: u32,
    popup: Option<CancellationToken>,
}

/// 托盘提醒状态：主窗口只推送“是否闪烁”，闪烁节奏与窗口跟随由这里统一处理。
#[derive(Default)]
pub struct TrayState(Mutex<Inner>);

impl TrayState {
    pub fn flashing(&self) -> bool {
        self.0.lock().expect("托盘状态锁被污染").flashing
    }

    pub fn sync(&self, flashing: bool, conversation_count: u32) -> TraySyncState {
        let mut inner = self.0.lock().expect("托盘状态锁被污染");
        inner.flashing = flashing;
        inner.conversation_count = conversation_count;
        TraySyncState { flashing }
    }

    fn begin_popup(&self) -> Option<CancellationToken> {
        let mut inner = self.0.lock().expect("托盘状态锁被污染");
        if inner.conversation_count == 0 || inner.popup.is_some() {
            return None;
        }
        let cancel = CancellationToken::new();
        inner.popup = Some(cancel.clone());
        Some(cancel)
    }

    fn cancel_popup(&self) {
        if let Some(cancel) = &self.0.lock().expect("托盘状态锁被污染").popup {
            cancel.cancel();
        }
    }

    fn finish_popup(&self) {
        self.0.lock().expect("托盘状态锁被污染").popup = None;
    }
}

/// 图标位图边长：任务栏在 200% 缩放下取 32px，这里留一倍余量，闪烁时不发虚。
const ICON_SIZE: u32 = 64;

/// 常态图标：托盘创建与闪烁恢复时共用同一份，避免清晰度跳变。
pub fn normal_icon() -> Option<Image<'static>> {
    // 解码 + Lanczos 缩放不便宜，闪烁每 700ms 取一次，缓存住只做克隆。
    static CACHE: OnceLock<Option<Image<'static>>> = OnceLock::new();
    CACHE.get_or_init(decode_normal_icon).clone()
}

fn decode_normal_icon() -> Option<Image<'static>> {
    let source = image::load_from_memory(include_bytes!("../../icons/icon.png")).ok()?;
    let canvas = image::imageops::resize(
        &source.to_rgba8(),
        ICON_SIZE,
        ICON_SIZE,
        image::imageops::FilterType::Lanczos3,
    );
    Some(Image::new_owned(canvas.into_raw(), ICON_SIZE, ICON_SIZE))
}

/// 闪烁的第 `phase` 帧是否让托盘图标消失；不闪烁时永远是可见帧。
fn hides_on_phase(flashing: bool, phase: u32) -> bool {
    flashing && phase % 2 == 1
}

pub fn start_flasher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut phase = 0_u32;
        let mut was_flashing = false;
        let mut hidden = false;
        loop {
            tokio::time::sleep(FLASH_INTERVAL).await;
            let flashing = app.state::<TrayState>().flashing();
            // 进入提醒状态时先把图标亮回来，再开始消失/出现，避免上一轮停在隐藏帧。
            if flashing && !was_flashing {
                phase = 0;
            }
            was_flashing = flashing;
            let hide_now = hides_on_phase(flashing, phase);
            if flashing {
                phase = phase.wrapping_add(1);
            }
            if hidden == hide_now {
                continue;
            }
            let Some(tray) = app.tray_by_id(TRAY_ID) else {
                continue;
            };
            if hide_now {
                // 透明帧：通知留在原位，只是画不出来，相邻图标不会挤进来。
                if super::tray_icon::hide(ICON_SIZE) {
                    hidden = true;
                }
            } else if super::tray_icon::show(&tray, normal_icon()) {
                hidden = false;
            }
        }
    });
}

fn build_popup(app: &AppHandle, script: String) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, POPUP_LABEL, WebviewUrl::App("index.html".into()))
        .title("Sageroom")
        .inner_size(POPUP_WIDTH, MIN_POPUP_HEIGHT)
        .min_inner_size(POPUP_WIDTH, MIN_POPUP_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .initialization_script(script)
        .build()
}

fn cursor_inside(app: &AppHandle, window: &WebviewWindow) -> bool {
    let (Ok(cursor), Ok(position), Ok(size)) = (
        app.cursor_position(),
        window.outer_position(),
        window.outer_size(),
    ) else {
        return false;
    };
    let left = position.x as f64;
    let top = position.y as f64;
    cursor.x >= left
        && cursor.x <= left + size.width as f64
        && cursor.y >= top
        && cursor.y <= top + size.height as f64
}

fn cursor_near_anchor(app: &AppHandle, anchor: PhysicalPosition<f64>) -> bool {
    let Ok(cursor) = app.cursor_position() else {
        return false;
    };
    let dx = cursor.x as f64 - anchor.x;
    let dy = cursor.y as f64 - anchor.y;
    (dx * dx + dy * dy).sqrt() <= ANCHOR_RADIUS
}

/// 列表窗口高度与 CSS 一一对应：1 项起、3 项封顶；超过 3 条由列表自身滚动。
fn popup_height(count: u32) -> f64 {
    let visible = count.clamp(1, MAX_VISIBLE_ITEMS);
    PANEL_INSET * 2.0 + visible as f64 * ITEM_HEIGHT + (visible - 1) as f64 * ITEM_GAP
}

/// 托盘图标的几何中心（物理像素）：面板水平对齐它，而不是在任务栏上方整体居中。
fn tray_icon_center(rect: &Rect, scale: f64) -> PhysicalPosition<f64> {
    let origin = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    PhysicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0)
}

fn show_popup(app: &AppHandle, window: &WebviewWindow, anchor: PhysicalPosition<f64>, count: u32) -> tauri::Result<()> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let logical_height = popup_height(count);
    let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
        // 四舍五入而非截断：高 DPI 下少 1 个物理像素也会触发滚动条。
        width: (POPUP_WIDTH * scale).round() as u32,
        height: (logical_height * scale).round() as u32,
    }));
    let size = window.outer_size().unwrap_or(tauri::PhysicalSize::new(
        POPUP_WIDTH as u32,
        MIN_POPUP_HEIGHT as u32,
    ));
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    // 水平方向贴着托盘图标（并夹在屏幕内），垂直方向贴工作区下沿，也就是任务栏上方。
    let (x, y) = match monitor {
        Some(monitor) => {
            let work = monitor.work_area();
            let screen = monitor.size();
            let screen_origin = monitor.position();
            let min_x = screen_origin.x as f64 + TASKBAR_GAP;
            let max_x = (screen_origin.x as f64 + screen.width as f64
                - size.width as f64
                - TASKBAR_GAP)
                .max(min_x);
            let x = (anchor.x - size.width as f64 / 2.0).clamp(min_x, max_x);
            let y = work.position.y as f64 + work.size.height as f64
                - size.height as f64
                - TASKBAR_GAP;
            (x, y)
        }
        None => (
            anchor.x - size.width as f64 / 2.0,
            anchor.y - size.height as f64 - TASKBAR_GAP,
        ),
    };
    window.set_position(PhysicalPosition::new(x, y))?;
    window.show()
}

async fn run_popup(app: &AppHandle, rect: &Rect, cancel: CancellationToken) -> tauri::Result<()> {
    let Some(state) = app.try_state::<AppState>() else { return Ok(()) };
    let Ok(worker) = state.worker() else { return Ok(()) };
    let generation = state.generation.clone();
    let Ok((generation, summary, appearance)) = worker.call(move |database| {
        let summary = database.get_inbox(&generation)?;
        let appearance = crate::storage::chat::read_appearance(&database.conn)?;
        Ok((generation, summary, appearance))
    }).await else { return Ok(()) };
    let count = summary.conversations.iter().filter(|item| item.unread_count > 0).count() as u32;
    if count == 0 || cancel.is_cancelled() {
        return Ok(());
    }
    // 初始化脚本在前端代码前执行，不会因首次加载尚未注册监听而丢数据。
    let data = serde_json::json!({ "generation": generation, "summary": summary, "appearance": appearance });
    let window = build_popup(app, format!("window.__TRAY_DATA__ = {data};"))?;
    let anchor = tray_icon_center(rect, window.scale_factor().unwrap_or(1.0));
    let result = if !cancel.is_cancelled() && cursor_near_anchor(app, anchor) {
        show_popup(app, &window, anchor, count)
    } else {
        Ok(())
    };
    if result.is_ok() {
        while window.is_visible().unwrap_or(false) {
            tokio::select! {
                _ = cancel.cancelled() => break,
                _ = tokio::time::sleep(Duration::from_millis(250)) => {
                    if !cursor_inside(app, &window) && !cursor_near_anchor(app, anchor) {
                        break;
                    }
                }
            }
        }
    }
    let destroyed = window.destroy();
    result.and(destroyed)
}

pub fn hide_popup(app: &AppHandle) {
    app.state::<TrayState>().cancel_popup();
}

pub fn on_icon_event(app: &AppHandle, event: &TrayIconEvent) {
    match event {
        TrayIconEvent::Enter { rect, .. } | TrayIconEvent::Move { rect, .. } => {
            let Some(cancel) = app.state::<TrayState>().begin_popup() else { return };
            let app = app.clone();
            let rect = *rect;
            // WebView2 不能从 Windows 事件回调里同步创建窗口。
            tauri::async_runtime::spawn(async move {
                if let Err(error) = run_popup(&app, &rect, cancel).await {
                    eprintln!("托盘面板打开或释放失败：{error}");
                }
                app.state::<TrayState>().finish_popup();
            });
        }
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => {
            hide_popup(app);
            super::lifecycle::show_main(app);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::TrayState;

    #[test]
    fn popup_stays_hidden_until_a_conversation_exists() {
        let state = TrayState::default();
        assert!(state.begin_popup().is_none());
        state.sync(false, 1);
        assert!(state.begin_popup().is_some());
        state.finish_popup();
        state.sync(false, 0);
        assert!(state.begin_popup().is_none());
    }

    #[test]
    fn popup_reservation_cancels_pending_creation_and_allows_reopening_after_destroy() {
        let state = TrayState::default();
        state.sync(false, 1);
        let first = state.begin_popup().unwrap();
        assert!(state.begin_popup().is_none());
        state.cancel_popup();
        assert!(first.is_cancelled());
        assert!(state.begin_popup().is_none());
        state.finish_popup();
        assert!(!state.begin_popup().unwrap().is_cancelled());
    }

    #[test]
    fn popup_height_matches_one_to_three_list_items() {
        // 面板 padding 8×2 + 边框 1×2 + 每项 52 + 项间距 2×(n-1)。
        assert_eq!(super::popup_height(0), 70.0);
        assert_eq!(super::popup_height(1), 70.0);
        assert_eq!(super::popup_height(2), 124.0);
        assert_eq!(super::popup_height(3), 178.0);
        // 超过 3 条窗口不再长高，滚动交给列表自身。
        assert_eq!(super::popup_height(9), 178.0);
    }

    #[test]
    fn flashing_flag_is_independent_of_conversation_count() {
        let state = TrayState::default();
        let synced = state.sync(true, 0);
        assert!(synced.flashing);
        assert!(state.flashing());
        assert!(state.begin_popup().is_none());
    }

    #[test]
    fn blink_alternates_between_hidden_and_visible() {
        // 不闪烁时永远可见，避免退出提醒后图标停在隐藏态上。
        assert!(!super::hides_on_phase(false, 0));
        assert!(!super::hides_on_phase(false, 1));
        // 闪烁时逐帧交替：0 可见、1 隐藏、2 可见……
        assert!(!super::hides_on_phase(true, 0));
        assert!(super::hides_on_phase(true, 1));
        assert!(!super::hides_on_phase(true, 2));
        assert!(super::hides_on_phase(true, 3));
    }

    #[test]
    fn normal_icon_is_opaque_and_has_expected_size() {
        let icon = super::normal_icon().expect("常态图标可解码");
        assert_eq!(icon.width(), super::ICON_SIZE);
        assert_eq!(icon.height(), super::ICON_SIZE);
        assert!(icon.rgba().chunks_exact(4).any(|pixel| pixel[3] > 0));
    }
}
