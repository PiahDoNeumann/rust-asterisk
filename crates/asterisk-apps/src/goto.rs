//! Goto dialplan application.
//!
//! Port of core goto functionality from Asterisk C. Provides Goto()
//! for unconditional jumps in the dialplan.

use crate::{DialplanApp, PbxExecResult};
use asterisk_core::channel::Channel;
use asterisk_core::pbx::{get_global_dialplan, Dialplan};
use tracing::{info, warn};

/// A parsed dialplan goto target.
#[derive(Debug, Clone)]
pub struct GotoTarget {
    /// Target context (None = stay in current).
    pub context: Option<String>,
    /// Target extension (None = stay in current).
    pub extension: Option<String>,
    /// Target priority.
    pub priority: String,
}

impl GotoTarget {
    /// Parse from comma-separated arguments.
    ///
    /// Formats:
    ///   priority
    ///   extension,priority
    ///   context,extension,priority
    pub fn parse(args: &str) -> Option<Self> {
        let parts: Vec<&str> = args.split(',').map(|s| s.trim()).collect();
        match parts.len() {
            1 => Some(Self {
                context: None,
                extension: None,
                priority: parts[0].to_string(),
            }),
            2 => Some(Self {
                context: None,
                extension: Some(parts[0].to_string()),
                priority: parts[1].to_string(),
            }),
            3 => Some(Self {
                context: Some(parts[0].to_string()),
                extension: Some(parts[1].to_string()),
                priority: parts[2].to_string(),
            }),
            _ => None,
        }
    }
}

/// The Goto() dialplan application.
///
/// Usage: Goto([[context,]extension,]priority)
///
/// Unconditional jump to a dialplan location. The priority can be
/// a number or a label. If context and/or extension are omitted,
/// the current values are used.
pub struct AppGoto;

impl DialplanApp for AppGoto {
    fn name(&self) -> &str {
        "Goto"
    }

    fn description(&self) -> &str {
        "Unconditional goto in the dialplan"
    }
}

impl AppGoto {
    /// Execute the Goto application.
    pub async fn exec(channel: &mut Channel, args: &str) -> PbxExecResult {
        let target = match GotoTarget::parse(args) {
            Some(t) => t,
            None => {
                warn!("Goto: requires [[context,]extension,]priority argument");
                return PbxExecResult::Failed;
            }
        };

        info!(
            "Goto: channel '{}' -> {},{},{}",
            channel.name,
            target.context.as_deref().unwrap_or("(current)"),
            target.extension.as_deref().unwrap_or("(current)"),
            target.priority,
        );

        // Set the channel's dialplan location so pbx_run continues
        // from the new position.
        if let Some(ctx) = &target.context {
            channel.context = ctx.clone();
        }
        if let Some(ext) = &target.extension {
            channel.exten = ext.clone();
        }

        channel.priority = resolve_priority(channel, &target.priority, "Goto");

        PbxExecResult::Success
    }
}

/// Find the priority number carrying `label` in the extension matching
/// `exten` in `context`.
pub fn label_priority(dp: &Dialplan, context: &str, exten: &str, label: &str) -> Option<i32> {
    let (_, ext) = dp.find_extension(context, exten)?;
    ext.priorities
        .values()
        .find(|p| p.label.as_deref() == Some(label))
        .map(|p| p.priority)
}

/// Resolve a Goto priority argument against the channel's (already updated)
/// context and extension: a number, "n" (next), or a label from the global
/// dialplan. Unknown labels fall back to priority 1.
pub fn resolve_priority(channel: &Channel, priority: &str, app: &str) -> i32 {
    if let Ok(p) = priority.parse::<i32>() {
        return p;
    }
    if priority.eq_ignore_ascii_case("n") {
        return channel.priority + 1;
    }
    if let Some(dp) = get_global_dialplan() {
        if let Some(p) = label_priority(&dp, &channel.context, &channel.exten, priority) {
            return p;
        }
    }
    warn!("{}: unknown priority label '{}', using 1", app, priority);
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use asterisk_core::pbx::{Extension, Priority};

    #[test]
    fn test_goto_target_priority_only() {
        let t = GotoTarget::parse("100").unwrap();
        assert!(t.context.is_none());
        assert!(t.extension.is_none());
        assert_eq!(t.priority, "100");
    }

    #[test]
    fn test_goto_target_exten_priority() {
        let t = GotoTarget::parse("s,1").unwrap();
        assert!(t.context.is_none());
        assert_eq!(t.extension.as_deref(), Some("s"));
        assert_eq!(t.priority, "1");
    }

    #[test]
    fn test_goto_target_full() {
        let t = GotoTarget::parse("default,s,1").unwrap();
        assert_eq!(t.context.as_deref(), Some("default"));
        assert_eq!(t.extension.as_deref(), Some("s"));
        assert_eq!(t.priority, "1");
    }

    #[tokio::test]
    async fn test_goto_exec() {
        let mut channel = Channel::new("SIP/test-001");
        let result = AppGoto::exec(&mut channel, "default,s,1").await;
        assert_eq!(result, PbxExecResult::Success);
    }

    #[test]
    fn test_label_priority_lookup() {
        let mut dp = Dialplan::new();
        let mut ext = Extension::new("506");
        for (n, label) in [(1, None), (2, None), (3, Some("lab".to_string()))] {
            ext.add_priority(Priority { priority: n, app: "NoOp".into(), app_data: String::new(), label });
        }
        dp.add_extension("default", ext);
        assert_eq!(label_priority(&dp, "default", "506", "lab"), Some(3));
        assert_eq!(label_priority(&dp, "default", "506", "nope"), None);
        assert_eq!(label_priority(&dp, "default", "999", "lab"), None);
    }
}
