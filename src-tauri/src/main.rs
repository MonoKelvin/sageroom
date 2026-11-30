#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    if std::env::args_os().any(|arg| arg == "--low-memory") {
        const KEY: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
        let mut args = std::env::var_os(KEY).unwrap_or_default();
        args.push(" --disable-gpu");
        // Windows 的进程环境支持并发访问；在创建任何 WebView2 窗口前统一设置。
        unsafe { std::env::set_var(KEY, args) };
    }

    sageroom_lib::run();
}
