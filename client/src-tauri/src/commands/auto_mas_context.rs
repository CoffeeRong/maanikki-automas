//! AUTO-MAS 受控会话端点。
//!
//! 这两个端点只在进程由 AUTO-MAS 启动（`--auto-mas-run-id` + `--web-port`）时可用：
//! - `GET /api/auto-mas/context`：让发起方证明"这个端口上的进程确实是我启动的那一个"。
//! - `POST /api/system/shutdown`：让发起方在证据收集完成后要求进程优雅退出。
//!
//! 两者都不涉及任务提交、结果判定或账号绑定；它们只回答"进程身份"与"可以退出了吗"。

use std::time::Duration;

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::state::get_all_states_impl;
use super::types::MaaState;
use crate::web_server::WebState;

/// AUTO-MAS 协作协议版本；必须与适配器侧 `PROTOCOL_VERSION` 一致。
pub const PROTOCOL_VERSION: u32 = 1;
/// MaaFramework `interface.json` 的接口版本；与 interface.json 中的 `interface_version` 一致。
pub const INTERFACE_VERSION: u32 = 2;
/// 返回 202 后延迟多久退出，给发起方留出读完响应的窗口。
const SHUTDOWN_DELAY_MS: u64 = 200;

/// `GET /api/auto-mas/context` 的响应体。
#[derive(Debug, Serialize)]
pub struct AutoMasContext {
    /// 本进程 pid；发起方必须与自己拥有的子进程 pid 一致。
    pub pid: u32,
    /// 应用版本（编译期 `CARGO_PKG_VERSION`）。
    pub app_version: &'static str,
    /// `interface.json` 接口版本。
    pub interface_version: u32,
    /// 本次运行标识，与启动参数逐字节一致。
    pub auto_mas_run_id: String,
    /// 自启动实例名，与启动参数逐字节一致。
    pub instance_name: String,
    /// 协作协议版本。
    pub protocol_version: u32,
}

/// 归属上下文。
///
/// 未由 AUTO-MAS 启动时返回 404：普通手工启动的 MaaNikki 不对外暴露会话信息。
pub(crate) async fn handle_get_auto_mas_context(
    State(state): State<WebState>,
) -> Response {
    let Some(launch) = state.auto_mas.as_deref().cloned() else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "not launched by AUTO-MAS" })),
        )
            .into_response();
    };
    (
        StatusCode::OK,
        Json(AutoMasContext {
            pid: std::process::id(),
            app_version: env!("CARGO_PKG_VERSION"),
            interface_version: INTERFACE_VERSION,
            auto_mas_run_id: launch.run_id,
            instance_name: launch.instance,
            protocol_version: PROTOCOL_VERSION,
        }),
    )
        .into_response()
}

/// `POST /api/system/shutdown` 的请求体。
#[derive(Debug, Deserialize)]
pub struct ShutdownRequest {
    /// 必须与本次运行的标识一致，否则拒绝。
    #[serde(default)]
    pub auto_mas_run_id: Option<String>,
}

/// 优雅退出。
///
/// 只在该进程由 AUTO-MAS 启动、令牌一致、且没有任何实例在运行时才接受；
/// 其余情况一律拒绝，避免普通窗口或正在跑任务的实例被远端关闭。
pub(crate) async fn handle_auto_mas_shutdown(
    State(state): State<WebState>,
    Json(body): Json<ShutdownRequest>,
) -> impl IntoResponse {
    let Some(launch) = state.auto_mas.as_deref() else {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "not launched by AUTO-MAS" })),
        );
    };
    if body.auto_mas_run_id.as_deref() != Some(launch.run_id.as_str()) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "run id mismatch" })),
        );
    }
    if any_instance_running(&state.maa_state) {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": "instance still running" })),
        );
    }

    let app = state.app_handle.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(SHUTDOWN_DELAY_MS)).await;
        log::info!("AUTO-MAS requested shutdown");
        app.exit(0);
    });

    (StatusCode::ACCEPTED, Json(json!({ "ok": true })))
}

fn any_instance_running(maa_state: &MaaState) -> bool {
    match get_all_states_impl(maa_state) {
        Ok(states) => states.instances.values().any(|state| state.is_running),
        // 状态不可读时按"仍在运行"处理：宁可拒绝退出，也不要打断任务。
        Err(_) => true,
    }
}
