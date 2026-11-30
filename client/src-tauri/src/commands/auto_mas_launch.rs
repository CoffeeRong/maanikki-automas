//! AUTO-MAS 受控启动：参数解析、严格端口与运行标识归属。
//!
//! 本模块只做"这次进程是不是被 AUTO-MAS 启动、启动目标是谁"的判定，
//! 不参与任务提交、结果采集或账号绑定。
use std::sync::OnceLock;

use super::auto_mas_batch::valid_uuid_v4;

/// 被 AUTO-MAS 启动时固化的启动身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoMasLaunch {
    /// 本次运行的关联标识（UUID v4，小写规范形式）。
    pub run_id: String,
    /// 自启动实例名，必须与 `--instance` 逐字节一致。
    pub instance: String,
    /// 严格绑定的本机端口；不参与 `port+offset` 漂移。
    pub web_port: u16,
}

/// 启动参数被拒绝的原因；文案面向用户，不含内部细节。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchRejection {
    /// 选项缺少值，或原始参数与 clap 解析结果不一致。
    InconsistentArguments,
    /// 运行标识缺失、重复或不是 UUID v4。
    InvalidRunId,
    /// 没有明确唯一的自启动实例。
    MissingInstance,
    /// 端口缺失、重复或超出允许范围。
    InvalidPort,
    /// 该路径下暂不支持任务后退出。
    QuitAfterRun,
}

impl LaunchRejection {
    pub fn message(self) -> &'static str {
        match self {
            Self::InconsistentArguments => "AUTO-MAS 启动参数不一致或缺少值",
            Self::InvalidRunId => "AUTO-MAS 运行标识无效或重复",
            Self::MissingInstance => "AUTO-MAS 必须明确指定唯一的自启动实例",
            Self::InvalidPort => "AUTO-MAS 端口参数无效或重复",
            Self::QuitAfterRun => "AUTO-MAS 实验启动暂不支持任务后退出",
        }
    }
}

impl std::fmt::Display for LaunchRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

/// 允许 AUTO-MAS 指定的端口范围：避开系统保留端口，同时拒绝 0（随机端口）。
const MIN_WEB_PORT: u16 = 1024;

/// Raw args are checked as well as clap's parsed values: clap's legacy
/// `ignore_errors` must not turn a malformed integration request into a normal
/// autostart that might fall back to another instance.
pub(crate) fn resolve_launch(
    args: &[String],
    parsed_run_id: Option<&str>,
    autostart: bool,
    parsed_instance: Option<&str>,
    quit_after_run: bool,
    parsed_web_port: Option<u16>,
) -> Result<Option<AutoMasLaunch>, LaunchRejection> {
    let has_marker = args.iter().any(|arg| {
        arg == "--auto-mas-run-id" || arg.starts_with("--auto-mas-run-id=")
    });
    if !has_marker {
        return if parsed_run_id.is_none() && parsed_web_port.is_none() {
            Ok(None)
        } else {
            Err(LaunchRejection::InconsistentArguments)
        };
    }

    let mut runs = Vec::new();
    let mut ports: Vec<&str> = Vec::new();
    let mut instance_count = 0;
    let mut instance_value: Option<&str> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--auto-mas-run-id"
            || arg == "--instance"
            || arg == "-i"
            || arg == "--web-port"
        {
            if i + 1 >= args.len() || args[i + 1].starts_with('-') {
                return Err(LaunchRejection::InconsistentArguments);
            }
            let value = args[i + 1].as_str();
            match arg.as_str() {
                "--auto-mas-run-id" => runs.push(value),
                "--web-port" => ports.push(value),
                _ => {
                    instance_count += 1;
                    instance_value = Some(value);
                }
            }
            i += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--auto-mas-run-id=") {
            runs.push(value);
        } else if let Some(value) = arg.strip_prefix("--web-port=") {
            ports.push(value);
        } else if let Some(value) = arg
            .strip_prefix("--instance=")
            .or_else(|| arg.strip_prefix("-i="))
        {
            instance_count += 1;
            instance_value = Some(value);
        } else if arg.starts_with("-i") && arg.len() > 2 {
            // Do not guess whether a combined short form was intended as an instance.
            instance_count += 1;
            instance_value = None;
        }
        i += 1;
    }

    if runs.is_empty() {
        return if parsed_run_id.is_none() {
            Ok(None)
        } else {
            Err(LaunchRejection::InconsistentArguments)
        };
    }
    let Some(run_id) = runs.first() else {
        return Err(LaunchRejection::InvalidRunId);
    };
    if runs.len() != 1 || !valid_uuid_v4(run_id) {
        return Err(LaunchRejection::InvalidRunId);
    }
    // 原始参数里有标识、clap 却没解析出来：这是解析链不一致，
    // 而不是调用方给了坏标识，报错要能让读日志的人分清。
    if parsed_run_id != Some(*run_id) {
        return Err(LaunchRejection::InconsistentArguments);
    }

    if !autostart
        || instance_count != 1
        || instance_value != parsed_instance
        || parsed_instance.is_none_or(|value| value.trim().is_empty())
    {
        return Err(LaunchRejection::MissingInstance);
    }

    // Until result delivery is implemented, the legacy quit callback could exit
    // before evidence is delivered. Refuse it for this opt-in path only.
    if quit_after_run {
        return Err(LaunchRejection::QuitAfterRun);
    }

    // 端口必须显式且唯一：AUTO-MAS 端按固定端口建立会话，
    // 静默漂移到 port+1 会让对端连到错误实例。
    if ports.len() != 1 {
        return Err(LaunchRejection::InvalidPort);
    }
    let parsed_port = ports[0]
        .parse::<u16>()
        .map_err(|_| LaunchRejection::InvalidPort)?;
    if parsed_web_port != Some(parsed_port) || parsed_port < MIN_WEB_PORT {
        return Err(LaunchRejection::InvalidPort);
    }
    let Some(instance) = parsed_instance else {
        return Err(LaunchRejection::MissingInstance);
    };

    Ok(Some(AutoMasLaunch {
        run_id: (*run_id).to_owned(),
        instance: instance.to_owned(),
        web_port: parsed_port,
    }))
}

/// 进程级启动身份；`None` 表示这次是普通手工启动。
static LAUNCH: OnceLock<Option<AutoMasLaunch>> = OnceLock::new();

/// 在创建窗口之前解析一次启动身份。
///
/// 被 AUTO-MAS 启动但参数不合法时以退出码 2 结束进程：
/// 宁可让 AUTO-MAS 立刻看到失败，也不要把错误的实例当成自启动目标。
pub fn init_launch() -> &'static Option<AutoMasLaunch> {
    LAUNCH.get_or_init(|| {
        let cli = super::system::init_cli();
        let args: Vec<String> = std::env::args_os()
            .skip(1)
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        match resolve_launch(
            &args,
            cli.auto_mas_run_id.as_deref(),
            cli.autostart,
            cli.instance.as_deref(),
            cli.quit_after_run,
            cli.web_port,
        ) {
            Ok(launch) => launch,
            Err(rejection) => {
                eprintln!("[auto-mas] invalid launch arguments: {rejection}");
                std::process::exit(2);
            }
        }
    })
}

/// 已解析的启动身份（可能为 `None`）。
pub fn launch() -> Option<&'static AutoMasLaunch> {
    init_launch().as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6ce30d85-6b90-4319-bc28-09c81a474182";

    fn a(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn legacy_without_marker_unmodified() {
        assert_eq!(
            resolve_launch(
                &a(&["--autostart", "-i", "x"]),
                None,
                true,
                Some("x"),
                true,
                None
            ),
            Ok(None)
        );
    }

    #[test]
    fn malformed_legacy_instance_is_not_reinterpreted() {
        assert_eq!(
            resolve_launch(&a(&["-i"]), None, true, None, false, None),
            Ok(None)
        );
    }

    #[test]
    fn full_request_resolves_to_launch_identity() {
        let args = a(&[
            "--autostart",
            "--instance",
            "配置一",
            "--auto-mas-run-id",
            ID,
            "--web-port",
            "12788",
        ]);
        assert_eq!(
            resolve_launch(&args, Some(ID), true, Some("配置一"), false, Some(12788)),
            Ok(Some(AutoMasLaunch {
                run_id: ID.to_string(),
                instance: "配置一".to_string(),
                web_port: 12788,
            }))
        );
    }

    #[test]
    fn missing_port_fails_closed() {
        let args = a(&["--autostart", "--instance", "配置一", "--auto-mas-run-id", ID]);
        assert_eq!(
            resolve_launch(&args, Some(ID), true, Some("配置一"), false, None),
            Err(LaunchRejection::InvalidPort)
        );
    }

    #[test]
    fn invalid_or_duplicate_port_fails_closed() {
        let base = ["--autostart", "--instance", "x", "--auto-mas-run-id", ID];
        let cases: [(&[&str], Option<u16>, LaunchRejection); 6] = [
            (&["--web-port", "80"], Some(80), LaunchRejection::InvalidPort),
            (&["--web-port", "0"], Some(0), LaunchRejection::InvalidPort),
            (&["--web-port", "abc"], Some(12788), LaunchRejection::InvalidPort),
            (
                &["--web-port", "12788", "--web-port", "12789"],
                Some(12788),
                LaunchRejection::InvalidPort,
            ),
            (&["--web-port", "12788"], Some(12789), LaunchRejection::InvalidPort),
            (&["--web-port"], Some(12788), LaunchRejection::InconsistentArguments),
        ];
        for (extra, parsed, expected) in cases {
            let args = a(&[base.as_slice(), extra].concat());
            assert_eq!(
                resolve_launch(&args, Some(ID), true, Some("x"), false, parsed),
                Err(expected),
                "args={args:?}"
            );
        }
    }

    #[test]
    fn exact_target_and_marker_are_required() {
        let args = a(&[
            "--autostart",
            "--instance",
            "配置一",
            "--auto-mas-run-id",
            ID,
            "--web-port",
            "12788",
        ]);
        assert!(resolve_launch(&args, Some(ID), false, Some("配置一"), false, Some(12788)).is_err());
        assert!(resolve_launch(&args, Some(ID), true, Some("其他"), false, Some(12788)).is_err());
        assert!(resolve_launch(&args, Some(ID), true, Some("配置一"), true, Some(12788)).is_err());
    }

    #[test]
    fn malformed_duplicate_and_ambiguous_options_fail_closed() {
        for args in [
            a(&["--auto-mas-run-id"]),
            a(&["--auto-mas-run-id="]),
            a(&["--auto-mas-run-id", ID, "--auto-mas-run-id", ID, "-i", "x"]),
            a(&["--auto-mas-run-id", ID, "-i", "x", "--instance", "y"]),
            a(&["--auto-mas-run-id", ID, "-ix"]),
            a(&["--auto-mas-run-id", "invalid", "-i", "x"]),
            a(&["--auto-mas-run-id", ID, "-i", " "]),
        ] {
            assert!(resolve_launch(&args, Some(ID), true, Some("x"), false, Some(12788)).is_err());
        }
    }

    #[test]
    fn supported_equals_forms_and_clap_mismatch() {
        let args = a(&[
            &format!("--auto-mas-run-id={ID}"),
            "--instance=x",
            "--web-port=12788",
        ]);
        assert!(resolve_launch(&args, Some(ID), true, Some("x"), false, Some(12788)).is_ok());
        assert_eq!(
            resolve_launch(&args, None, true, Some("x"), false, Some(12788)),
            Err(LaunchRejection::InconsistentArguments)
        );
    }
}
