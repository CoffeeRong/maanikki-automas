//! Experimental opt-in launch correlation; no result transport or account binding.
use super::auto_mas_batch::valid_uuid_v4;

/// Raw args are checked as well as clap's parsed values: clap's legacy
/// `ignore_errors` must not turn a malformed integration request into a normal
/// autostart that might fall back to another instance.
pub(crate) fn launch_run_id(
    args: &[String],
    parsed_run_id: Option<&str>,
    autostart: bool,
    parsed_instance: Option<&str>,
    quit_after_run: bool,
) -> Result<Option<String>, &'static str> {
    let has_marker = args
        .iter()
        .any(|arg| arg == "--auto-mas-run-id" || arg.starts_with("--auto-mas-run-id="));
    if !has_marker {
        return if parsed_run_id.is_none() {
            Ok(None)
        } else {
            Err("AUTO-MAS 启动参数不一致")
        };
    }
    let mut runs = Vec::new();
    let mut instance_count = 0;
    let mut instance_value: Option<&str> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--auto-mas-run-id" || arg == "--instance" || arg == "-i" {
            if i + 1 >= args.len() || args[i + 1].starts_with('-') {
                return Err("AUTO-MAS 启动参数缺少值");
            }
            let value = args[i + 1].as_str();
            if arg == "--auto-mas-run-id" {
                runs.push(value);
            } else {
                instance_count += 1;
                instance_value = Some(value);
            }
            i += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--auto-mas-run-id=") {
            runs.push(value);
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
            Err("AUTO-MAS 启动参数不一致")
        };
    }
    if runs.len() != 1 || parsed_run_id != Some(runs[0]) || !valid_uuid_v4(runs[0]) {
        return Err("AUTO-MAS 运行标识无效或重复");
    }
    if !autostart
        || instance_count != 1
        || instance_value != parsed_instance
        || parsed_instance.is_none_or(|value| value.trim().is_empty())
    {
        return Err("AUTO-MAS 必须明确指定唯一的自启动实例");
    }
    // Until result delivery is implemented, the legacy quit callback could exit
    // before evidence is delivered. Refuse it for this opt-in path only.
    if quit_after_run {
        return Err("AUTO-MAS 实验启动暂不支持任务后退出");
    }
    Ok(Some(runs[0].to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "6ce30d85-6b90-4319-bc28-09c81a474182";
    fn a(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }
    #[test]
    fn legacy_without_marker_unmodified() {
        assert_eq!(
            launch_run_id(&a(&["--autostart", "-i", "x"]), None, true, Some("x"), true),
            Ok(None)
        );
    }
    #[test]
    fn malformed_legacy_instance_is_not_reinterpreted() {
        assert_eq!(
            launch_run_id(&a(&["-i"]), None, true, None, false),
            Ok(None)
        );
    }
    #[test]
    fn exact_target_and_marker_are_required() {
        let args = a(&[
            "--autostart",
            "--instance",
            "配置一",
            "--auto-mas-run-id",
            ID,
        ]);
        assert_eq!(
            launch_run_id(&args, Some(ID), true, Some("配置一"), false),
            Ok(Some(ID.to_string()))
        );
        assert!(launch_run_id(&args, Some(ID), false, Some("配置一"), false).is_err());
        assert!(launch_run_id(&args, Some(ID), true, Some("其他"), false).is_err());
        assert!(launch_run_id(&args, Some(ID), true, Some("配置一"), true).is_err());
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
            assert!(launch_run_id(&args, Some(ID), true, Some("x"), false).is_err());
        }
    }
    #[test]
    fn supported_equals_forms_and_clap_mismatch() {
        let args = a(&[
            "--auto-mas-run-id=6ce30d85-6b90-4319-bc28-09c81a474182",
            "--instance=x",
        ]);
        assert!(launch_run_id(&args, Some(ID), true, Some("x"), false).is_ok());
        assert!(launch_run_id(&args, None, true, Some("x"), false).is_err());
    }
}
