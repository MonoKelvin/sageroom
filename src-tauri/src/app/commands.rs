use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

use super::{lifecycle, state::AppState};
use crate::domain::{contracts::*, error::AppResult};

fn trusted_window(window: &WebviewWindow) -> AppResult<()> {
    // 托盘面板是本应用创建的本地窗口，需要读取同一个本地数据源；
    // 其余窗口一律拒绝，避免外部页面借用 IPC。
    if !matches!(window.label(), "main" | crate::app::tray::POPUP_LABEL) {
        return Err(AppError::new(
            ErrorCode::PermissionDenied,
            "此窗口没有本地聊天权限。",
        ));
    }
    let url = window
        .url()
        .map_err(|_| AppError::new(ErrorCode::PermissionDenied, "无法确认本地窗口来源。"))?;
    let bundled = (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        || (matches!(url.scheme(), "http" | "https")
            && url.host_str() == Some("tauri.localhost")
            && url.port().is_none());
    let development = cfg!(debug_assertions)
        && url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port() == Some(1420);
    if !bundled && !development {
        return Err(AppError::new(
            ErrorCode::PermissionDenied,
            "仅本地应用界面可以使用此操作。",
        ));
    }
    Ok(())
}

fn decode<T: DeserializeOwned>(request: Value) -> AppResult<T> {
    serde_json::from_value(request)
        .map_err(|_| AppError::invalid("request", "请求字段、类型或枚举不符合当前合同。"))
}

// Tauri 的异步 State 参数要求 Result，业务错误仍由统一 envelope 承载。
#[tauri::command]
pub async fn app_get_snapshot(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AppSnapshot>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.snapshot(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn chat_send(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ChatSendResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.send_message(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn chat_recall(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ChatRecallResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.recall_message(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn chat_resolve_quotes(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Vec<ChatMessage>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.resolve_quotes(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn chat_list(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<MessagePage>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.list_messages(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn chat_search(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<SearchPage>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state
            .worker()?
            .search
            .search(window.label().to_owned(), decode(request)?)
            .await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub fn cancel_search(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> ApiResponse<CancelSearchResult> {
    let result = (|| {
        trusted_window(&window)?;
        state
            .worker()?
            .search
            .cancel(window.label(), decode(request)?)
    })();
    result.into()
}

#[tauri::command]
pub async fn room_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Room>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.save_room(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn appearance_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Appearance>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.save_appearance(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn news_configuration_get(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<NewsConfigurationState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.news_configuration(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn news_configuration_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<NewsConfigurationState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.save_news_configuration(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn news_secret_status(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<NewsSecretStatus>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.news_secret_status(decode(request)?).await
    }.await;
    Ok(result.into())
}

#[tauri::command]
pub async fn news_secret_set(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<NewsSecretStatus>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.set_news_secret(decode(request)?).await
    }.await;
    Ok(result.into())
}

#[tauri::command]
pub async fn news_preview(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<NewsPreviewResponse>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.preview_news(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn open_external_link(
    window: WebviewWindow,
    request: Value,
) -> Result<ApiResponse<()>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let value: serde_json::Value = decode(request)?;
        let url = value
            .get("url")
            .and_then(|item| item.as_str())
            .ok_or_else(|| AppError::invalid("url", "缺少链接地址。"))?;
        let parsed = url::Url::parse(url)
            .map_err(|_| AppError::invalid("url", "链接格式无效。"))?;
        if !crate::app::external_links::is_external(&parsed) {
            return Err(AppError::invalid("url", "只允许打开外部网页链接。"));
        }
        crate::app::external_links::open_external(&parsed);
        Ok(())
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn data_directory_pick(
    window: WebviewWindow,
) -> Result<ApiResponse<Option<String>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        Ok(window
            .app_handle()
            .dialog()
            .file()
            .blocking_pick_folder()
            .and_then(|path| path.into_path().ok()).and_then(|path| path.to_str().map(str::to_owned)))
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn data_directory_migrate(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<()>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: DataDirectoryMigrateRequest = decode(request)?;
        state.worker()?.call(move |database| database.check_generation(&request.data_generation_id)).await?;
        let app = window.app_handle();
        let config_dir = app.path().app_config_dir().map_err(|error| AppError::new(crate::domain::contracts::ErrorCode::IoError, error.to_string()))?;
        // 二次迁移必须从当前实际生效的根目录复制，而不是回退到默认目录。
        let current = crate::storage::data_root::configured_root(&config_dir)
            .or_else(|| app.path().app_local_data_dir().ok())
            .ok_or_else(|| AppError::new(crate::domain::contracts::ErrorCode::IoError, "无法确定当前数据目录。"))?;
        crate::storage::data_root::migrate(&current, &config_dir, std::path::Path::new(&request.target))
            .map_err(|message| AppError::new(crate::domain::contracts::ErrorCode::IoError, message))
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn data_directory_reset(
    window: WebviewWindow,
) -> Result<ApiResponse<()>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let app = window.app_handle();
        let config_dir = app.path().app_config_dir().map_err(|error| AppError::new(crate::domain::contracts::ErrorCode::IoError, error.to_string()))?;
        crate::storage::data_root::reset(&config_dir)
            .map_err(|message| AppError::new(crate::domain::contracts::ErrorCode::IoError, message))
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn ui_preferences_get(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<UiPreferences>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: UiPreferencesGetRequest = decode(request)?;
        state.worker()?.get_ui_preferences(request.data_generation_id).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn ui_preferences_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<()>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: UiPreferencesSaveRequest = decode(request)?;
        state.worker()?.save_ui_preferences(request.data_generation_id, request.preferences).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn tray_sync(
    window: WebviewWindow,
    state: State<'_, AppState>,
    tray: State<'_, crate::app::tray::TrayState>,
    request: Value,
) -> Result<ApiResponse<TraySyncState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: TraySyncRequest = decode(request)?;
        state
            .worker()?
            .call(move |database| database.check_generation(&request.data_generation_id))
            .await?;
        let synced = tray.sync(request.flashing, request.conversation_count);
        // 会话被删空时，已经弹出的面板要立刻收掉，不能等到鼠标移出。
        if request.conversation_count == 0 {
            crate::app::tray::hide_popup(window.app_handle());
        }
        Ok(synced)
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn tray_open_main(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<TrayOpenResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: TrayOpenRequest = decode(request)?;
        let app = window.app_handle();
        // 先完成“打开主界面”这个用户明确意图，再做标已读：
        // 标已读依赖数据库 worker，若它排队或失败，不能拖住窗口唤回。
        state.request_chat_open();
        let opened = crate::app::lifecycle::show_main(app);
        crate::app::tray::hide_popup(app);
        let _ = app.emit_to("main", "sageroom-open-chat", ());
        if let Some(through_seq) = request.through_seq {
            let _ = state
                .mark_inbox_read(InboxMarkReadRequest {
                    data_generation_id: request.data_generation_id,
                    client_request_id: uuid::Uuid::now_v7().to_string(),
                    conversation_id: request.conversation_id,
                    through_seq,
                })
                .await;
        }
        Ok(TrayOpenResult { opened })
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn consume_chat_open(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ChatOpenState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let _: ChatOpenRequest = decode(request)?;
        Ok(ChatOpenState { requested: state.consume_chat_open() })
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn autostart_status(
    window: WebviewWindow,
    request: Value,
) -> Result<ApiResponse<AutostartState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let _: AutostartRequest = decode(request)?;
        let autolaunch = window.app_handle().autolaunch();
        let enabled = autolaunch
            .is_enabled()
            .map_err(|error| AppError::new(ErrorCode::IoError, error.to_string()))?;
        Ok(AutostartState { enabled })
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn autostart_set(
    window: WebviewWindow,
    request: Value,
) -> Result<ApiResponse<AutostartState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AutostartSetRequest = decode(request)?;
        let autolaunch = window.app_handle().autolaunch();
        if request.enabled {
            autolaunch
                .enable()
                .map_err(|error| AppError::new(ErrorCode::IoError, error.to_string()))?;
        } else {
            autolaunch
                .disable()
                .map_err(|error| AppError::new(ErrorCode::IoError, error.to_string()))?;
        }
        let enabled = autolaunch
            .is_enabled()
            .map_err(|error| AppError::new(ErrorCode::IoError, error.to_string()))?;
        Ok(AutostartState { enabled })
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn inbox_get(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<InboxSummary>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.inbox(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn inbox_mark_read(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<InboxSummary>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.mark_inbox_read(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn inbox_set_muted(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<InboxSummary>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.set_inbox_muted(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn global_configuration_get(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<GlobalConfiguration>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.global_configuration(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn global_configuration_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<GlobalConfiguration>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state
            .worker()?
            .save_global_configuration(decode(request)?)
            .await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn agent_list(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Vec<AgentConfiguration>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.list_agents(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn agent_delete(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<()>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.delete_agent(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn agent_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AgentConfiguration>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.save_agent(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn agent_workspace_open(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<()>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: ExperienceAgentRequest = decode(request)?;
        let path = state.worker()?.call(move |database| {
            database.ensure_tool_workspace(&request.data_generation_id, &request.agent_id)
        }).await?;
        if !crate::app::external_links::open_path(&path) {
            return Err(AppError::new(ErrorCode::IoError, "无法打开工作区，请检查系统文件管理器。"));
        }
        Ok(())
    }.await;
    Ok(result.into())
}

#[tauri::command]
pub async fn agent_runtime_control(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AgentRuntimeState>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.control_agent_runtime(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn user_profile_get(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<UserProfile>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.get_user_profile(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn user_profile_save(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<UserProfile>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.worker()?.save_user_profile(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn secret_set(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<SecretStatus>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.set_secret(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn secret_status(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<SecretStatus>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.secret_status(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn model_profile_test(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ModelTestResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.test_model(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn development_model_import(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<GlobalConfiguration>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.import_development_model(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn avatar_import(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Option<AvatarObject>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AvatarImportRequest = decode(request)?;
        let worker = state.worker()?;
        let generation = request.data_generation_id.clone();
        worker
            .call(move |database| database.check_generation(&generation))
            .await?;
        let _permit = state
            .avatar_gate
            .try_acquire()
            .map_err(|_| AppError::new(ErrorCode::Backpressure, "请先完成当前头像选择。"))?;
        let normalized = tauri::async_runtime::spawn_blocking(move || -> AppResult<_> {
            let selected = window
                .dialog()
                .file()
                .set_parent(&window)
                .set_title("选择头像")
                .add_filter("PNG / JPEG", &["png", "jpg", "jpeg"])
                .blocking_pick_file();
            let Some(selected) = selected else {
                return Ok(None);
            };
            let path = selected
                .into_path()
                .map_err(|_| AppError::invalid("avatar", "只能选择本地 PNG/JPEG 文件。"))?;
            crate::attachments::avatar::read_selection(&path).map(Some)
        })
        .await
        .map_err(|_| AppError::new(ErrorCode::InternalError, "头像读取未完成。"))??;
        let Some(normalized) = normalized else {
            return Ok(None);
        };
        worker
            .call(move |database| database.import_avatar(&request.data_generation_id, normalized))
            .await
            .map(Some)
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn avatar_read(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AvatarData>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AvatarReadRequest = decode(request)?;
        state
            .worker()?
            .call(move |database| {
                database.read_avatar(&request.data_generation_id, &request.avatar_id)
            })
            .await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn attachment_pick(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AttachmentImportResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AttachmentImportRequest = decode(request)?;
        let worker = state.worker()?;
        let generation = request.data_generation_id.clone();
        let images_only = request.images_only;
        worker
            .call(move |database| database.check_generation(&generation))
            .await?;
        let selected = tauri::async_runtime::spawn_blocking(move || {
            let mut builder = window
                .dialog()
                .file()
                .set_parent(&window)
                .set_title(if images_only { "选择图片" } else { "选择要发送的文件" });
            if images_only {
                builder = builder.add_filter(
                    "图片",
                    &["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif"],
                );
            }
            builder.blocking_pick_files()
        })
        .await
        .map_err(|_| AppError::new(ErrorCode::InternalError, "文件读取未完成。"))?;
        let Some(paths) = selected else {
            return Ok(AttachmentImportResult {
                attachments: Vec::new(),
            });
        };
        let paths = paths.into_iter().take(9).map(|file| {
            file.into_path().map_err(|_| AppError::invalid("attachment", "只能选择本地文件。"))
        }).collect::<AppResult<Vec<_>>>()?;
        let mut attachments = Vec::<AttachmentObject>::with_capacity(paths.len());
        for path in paths {
            let result = async {
                let item = tauri::async_runtime::spawn_blocking(move || crate::attachments::file::read_selection(&path))
                    .await
                    .map_err(|_| AppError::new(ErrorCode::InternalError, "文件读取未完成。"))??;
                let generation = request.data_generation_id.clone();
                worker.call(move |database| database.import_attachment(&generation, item)).await
            }.await;
            match result {
                Ok(attachment) => attachments.push(attachment),
                Err(error) => {
                    if !attachments.is_empty() {
                        let ids = attachments.into_iter().map(|attachment| attachment.id).collect::<Vec<_>>();
                        let generation = request.data_generation_id;
                        let _ = worker.call(move |database| database.discard_attachments(&generation, &ids)).await;
                    }
                    return Err(error);
                }
            }
        }
        Ok(AttachmentImportResult { attachments })
    }
    .await;
    Ok(result.into())
}

/// 粘贴板里的图片走这里：前端把 Blob 转成 base64，省掉临时文件中转。
#[tauri::command]
pub async fn attachment_paste(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AttachmentObject>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AttachmentPasteRequest = decode(request)?;
        let bytes = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            request.data_base64.as_bytes(),
        )
        .map_err(|_| AppError::invalid("attachment", "图片数据损坏，请重新粘贴。"))?;
        let incoming = crate::attachments::file::prepare(&request.file_name, bytes)?;
        let generation = request.data_generation_id.clone();
        state
            .worker()?
            .call(move |database| database.import_attachment(&generation, incoming))
            .await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn attachment_read(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AttachmentData>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AttachmentReadRequest = decode(request)?;
        state
            .worker()?
            .call(move |database| {
                database.read_attachment(&request.data_generation_id, &request.attachment_id)
            })
            .await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn attachment_open(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<bool>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AttachmentOpenRequest = decode(request)?;
        let path = state
            .worker()?
            .call(move |database| {
                database.attachment_path(&request.data_generation_id, &request.attachment_id)
            })
            .await?;
        if !crate::app::external_links::open_path(&path) {
            return Err(AppError::new(
                ErrorCode::CapabilityUnsupported,
                "没有找到能打开这个文件的程序。",
            ));
        }
        Ok(true)
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn attachment_discard(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<AttachmentDiscardResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        let request: AttachmentDiscardRequest = decode(request)?;
        let discarded = state
            .worker()?
            .call(move |database| {
                database.discard_attachments(&request.data_generation_id, &request.attachment_ids)
            })
            .await?;
        Ok(AttachmentDiscardResult { discarded })
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub fn app_request_exit(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> ApiResponse<ExitResult> {
    let result = (|| {
        trusted_window(&window)?;
        let request: ExitRequest = decode(request)?;
        if request
            .data_generation_id
            .is_some_and(|generation| generation != state.generation)
        {
            return Err(AppError::new(
                ErrorCode::DataGenerationChanged,
                "应用运行世代已改变，请重新确认退出。",
            ));
        }
        lifecycle::prepare_exit(window.app_handle().clone())
    })();
    result.into()
}

#[tauri::command]
pub async fn experience_list(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Vec<ExperienceEntry>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.experience_list(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn experience_add(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ExperienceEntry>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.experience_add(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn experience_update(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ExperienceEntry>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.experience_update(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn experience_delete(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Vec<ExperienceEntry>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.experience_delete(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn experience_prune(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<Vec<ExperienceEntry>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.experience_prune(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn model_profile_list(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Value,
) -> Result<ApiResponse<ModelListResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        state.list_models(decode(request)?).await
    }
    .await;
    Ok(result.into())
}

#[tauri::command]
pub async fn app_exit_ready(
    window: WebviewWindow,
    request: Value,
) -> Result<ApiResponse<ExitResult>, AppError> {
    let result = async {
        trusted_window(&window)?;
        lifecycle::exit_ready(
            window.app_handle().clone(),
            window.label(),
            decode(request)?,
        )
        .await
    }
    .await;
    Ok(result.into())
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClipboardContent {
    Text { text: String },
    Image { data_base64: String },
}

#[tauri::command]
pub async fn clipboard_read(
    window: WebviewWindow,
) -> Result<ApiResponse<Option<ClipboardContent>>, AppError> {
    let result = async {
        trusted_window(&window)?;
        tauri::async_runtime::spawn_blocking(read_clipboard)
            .await
            .map_err(|_| AppError::new(ErrorCode::InternalError, "无法读取系统剪贴板。"))?
    }
    .await;
    Ok(result.into())
}

#[cfg(windows)]
fn read_clipboard() -> AppResult<Option<ClipboardContent>> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use crate::attachments::file::IMAGE_LIMIT;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_UNICODETEXT};

    const BITMAP_LIMIT: usize = 128 * 1024 * 1024;
    let mut opened = false;
    for _ in 0..8 {
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    if !opened {
        return Err(AppError::new(
            ErrorCode::CapabilityUnsupported,
            "剪贴板正被其他程序占用，请稍后重试。",
        ));
    }

    let png_format = unsafe { RegisterClipboardFormatW(windows_sys::w!("PNG")) };
    let read = (|| -> AppResult<_> {
        let formats = [
            png_format,
            CF_DIBV5.into(),
            CF_DIB.into(),
            CF_UNICODETEXT.into(),
        ];
        let Some(format) = formats
            .into_iter()
            .find(|format| *format != 0 && unsafe { IsClipboardFormatAvailable(*format) } != 0)
        else {
            return Ok(None);
        };
        let handle = unsafe { GetClipboardData(format) };
        let size = unsafe { GlobalSize(handle) };
        let limit = if format == u32::from(CF_DIB) || format == u32::from(CF_DIBV5) {
            BITMAP_LIMIT
        } else {
            IMAGE_LIMIT as usize
        };
        if size > limit {
            return Err(AppError::invalid("clipboard", "剪贴板内容过大。"));
        }
        let unavailable = || {
            AppError::new(ErrorCode::CapabilityUnsupported, "无法读取系统剪贴板。")
        };
        if size == 0 {
            return Err(unavailable());
        }
        let pointer = unsafe { GlobalLock(handle) }.cast::<u8>();
        if pointer.is_null() {
            return Err(unavailable());
        }
        let bytes = unsafe { std::slice::from_raw_parts(pointer, size) }.to_vec();
        unsafe { GlobalUnlock(handle) };
        Ok(Some((format, bytes)))
    })();
    unsafe { CloseClipboard() };

    let Some((format, mut bytes)) = read? else {
        return Ok(None);
    };
    if format == u32::from(CF_UNICODETEXT) {
        let text = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect::<Vec<_>>();
        return Ok(Some(ClipboardContent::Text {
            text: String::from_utf16_lossy(&text),
        }));
    }
    // 截图工具可能只提供 DIB，不提供可直接作为附件的 PNG。
    if format != png_format {
        bytes = clipboard_bitmap_to_png(&bytes, BITMAP_LIMIT as u64)?;
    } else if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(AppError::invalid("clipboard", "无法读取剪贴板中的图片。"));
    }
    if bytes.len() as u64 > IMAGE_LIMIT {
        return Err(AppError::invalid(
            "clipboard",
            &format!("剪贴板图片超过 {} MiB。", IMAGE_LIMIT / 1024 / 1024),
        ));
    }
    Ok(Some(ClipboardContent::Image {
        data_base64: STANDARD.encode(bytes),
    }))
}

#[cfg(windows)]
fn clipboard_bitmap_to_png(bytes: &[u8], bitmap_limit: u64) -> AppResult<Vec<u8>> {
    use image::{DynamicImage, ImageDecoder, ImageFormat, codecs::bmp::BmpDecoder};
    use std::io::Cursor;

    let invalid = |_| AppError::invalid("clipboard", "无法读取剪贴板中的图片。");
    let decoder = BmpDecoder::new_without_file_header(Cursor::new(bytes)).map_err(invalid)?;
    if decoder.total_bytes() > bitmap_limit {
        return Err(AppError::invalid("clipboard", "剪贴板图片尺寸过大。"));
    }
    let image = DynamicImage::from_decoder(decoder).map_err(invalid)?;
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).map_err(invalid)?;
    Ok(png.into_inner())
}

#[cfg(all(test, windows))]
mod clipboard_tests {
    use super::clipboard_bitmap_to_png;

    #[test]
    fn converts_clipboard_dib_without_a_file_header() {
        let mut dib = [0u8; 44];
        dib[..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        dib[40..44].copy_from_slice(&[30, 20, 10, 0]);
        let png = clipboard_bitmap_to_png(&dib, 44).unwrap();
        let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .unwrap()
            .to_rgb8();
        assert_eq!(image.dimensions(), (1, 1));
        assert_eq!(image.get_pixel(0, 0).0, [10, 20, 30]);
    }

    #[test]
    fn rejects_invalid_clipboard_bitmap() {
        assert!(clipboard_bitmap_to_png(&[], 44).is_err());
    }
}

#[cfg(not(windows))]
fn read_clipboard() -> AppResult<Option<ClipboardContent>> {
    Err(AppError::new(
        ErrorCode::CapabilityUnsupported,
        "当前平台暂不支持读取剪贴板。",
    ))
}
