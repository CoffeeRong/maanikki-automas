//! AUTO-MAS run correlation validation. A token identifies a batch, not a user
//! or game account, and is not by itself proof of trusted process ownership.

use std::collections::HashSet;

pub(crate) fn valid_uuid_v4(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (idx, byte) in bytes.iter().enumerate() {
        if [8, 13, 18, 23].contains(&idx) {
            if *byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_digit() && !(b'a'..=b'f').contains(byte) {
            return false;
        }
    }
    bytes[14] == b'4' && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
}

/// Restrict correlated batches to fresh UUIDs and individually tracked tasks.
/// Legacy starts with no token retain their previous behavior.
pub(crate) fn validate_batch<'a>(
    run_id: Option<&str>,
    reset_state: bool,
    selected_ids: impl IntoIterator<Item = Option<&'a str>>,
) -> Result<(), &'static str> {
    let Some(run_id) = run_id else {
        return Ok(());
    };
    if !reset_state || !valid_uuid_v4(run_id) {
        return Err("无效的 AUTO-MAS 运行标识或追加批次");
    }
    let mut ids = HashSet::new();
    for id in selected_ids {
        let Some(id) = id.filter(|id| !id.trim().is_empty()) else {
            return Err("AUTO-MAS 批次中的任务缺少唯一标识");
        };
        if !ids.insert(id) {
            return Err("AUTO-MAS 批次中的任务标识重复");
        }
    }
    if ids.is_empty() || ids.len() > 10000 {
        return Err("AUTO-MAS 批次的任务数量无效");
    }
    Ok(())
}

/// Metadata appears only after the complete enqueue attempt, under the same lock
/// that protects the task-state snapshot. Append starts invalidate correlation.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BatchMetadata {
    pub run_id: String,
    pub requested_tasks: usize,
    pub submitted_tasks: usize,
}

pub(crate) fn completed_submission(
    run_id: Option<&str>,
    reset_state: bool,
    requested: usize,
    submitted: usize,
) -> Option<BatchMetadata> {
    if !reset_state || submitted > requested {
        return None;
    }
    run_id.map(|run_id| BatchMetadata {
        run_id: run_id.to_owned(),
        requested_tasks: requested,
        submitted_tasks: submitted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const RUN: &str = "6ce30d85-6b90-4319-bc28-09c81a474182";
    #[test]
    fn metadata_captures_partial_submission_and_invalidates_append() {
        let partial = completed_submission(Some(RUN), true, 3, 2).unwrap();
        assert_eq!(partial.requested_tasks, 3);
        assert_eq!(partial.submitted_tasks, 2);
        assert_eq!(partial.run_id, RUN);
        assert!(completed_submission(Some(RUN), false, 3, 2).is_none());
        assert!(completed_submission(None, true, 3, 3).is_none());
        assert!(completed_submission(Some(RUN), true, 2, 3).is_none());
    }
    #[test]
    fn valid_fresh_run() {
        assert!(validate_batch(Some(RUN), true, [Some("a"), Some("b")]).is_ok());
    }
    #[test]
    fn legacy_is_not_restricted() {
        assert!(validate_batch(None, false, [None]).is_ok());
    }
    #[test]
    fn reject_invalid_contexts() {
        for token in [
            "bad",
            "6ce30d85-6b90-1319-bc28-09c81a474182",
            "6CE30D85-6B90-4319-BC28-09C81A474182",
            "6ce30d85-6b90-4319-0c28-09c81a474182",
        ] {
            assert!(validate_batch(Some(token), true, [Some("a")]).is_err());
        }
        assert!(validate_batch(Some(RUN), false, [Some("a")]).is_err());
    }
    #[test]
    fn reject_missing_duplicate_empty_and_overlarge_task_ids() {
        assert!(validate_batch(Some(RUN), true, [None]).is_err());
        assert!(validate_batch(Some(RUN), true, [Some("")]).is_err());
        assert!(validate_batch(Some(RUN), true, [Some("a"), Some("a")]).is_err());
        assert!(validate_batch(Some(RUN), true, std::iter::empty()).is_err());
        let items: Vec<String> = (0..10001).map(|n| n.to_string()).collect();
        assert!(validate_batch(Some(RUN), true, items.iter().map(|v| Some(v.as_str()))).is_err());
    }
}
