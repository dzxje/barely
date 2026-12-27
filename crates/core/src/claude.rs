//! Claude Code hook messages and settings.json wiring.
use crate::agents::Phase;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Command-line flag that marks our hook entries in Claude Code's settings.
pub const FLAG: &str = "--claude-hook";

const EVENTS: &[&str] = &["PermissionRequest", "Notification", "Stop", "StopFailure", "UserPromptSubmit", "SessionEnd"];
const NOTIFY_MATCHER: &str = "permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input";

/// What a Claude Code hook told the shell about a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub session: String,
    pub project: String,
    pub phase: Phase,
    #[serde(default)]
    pub window: isize,
    /// Its program has other windows too, and it may be in one of those.
    #[serde(default)]
    pub unsure: bool,
}

fn project(cwd: &str) -> String {
    cwd.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").chars().take(60).collect()
}

/// Turn a Claude Code hook payload from stdin into a shell update, if it matters.
pub fn hear(json: &str) -> Option<Told> {
    let v: Value = serde_json::from_str(json.strip_prefix('\u{feff}').unwrap_or(json)).ok()?;
    let raw_session = v.get("session_id")?.as_str()?;
    if raw_session.is_empty() {
        return None;
    }
    let phase = match v.get("hook_event_name")?.as_str()? {
        "PermissionRequest" => {
            if v.get("tool_name").and_then(Value::as_str) == Some("AskUserQuestion") {
                Phase::Question
            } else {
                Phase::Approval
            }
        }
        "Notification" => match v.get("notification_type").and_then(Value::as_str)? {
            "permission_prompt" => Phase::Approval,
            "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => Phase::Question,
            _ => return None,
        },
        "Stop" => {
            if v.get("agent_id").is_some_and(|a| !a.is_null() && a.as_str() != Some("")) {
                return None;
            }
            let live = v
                .get("background_tasks")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|t| matches!(t.get("type").and_then(Value::as_str), Some("subagent" | "workflow" | "teammate" | "cloud session"))));
            if live {
                Phase::Working
            } else {
                Phase::Done
            }
        }
        "StopFailure" => Phase::Failed,
        "UserPromptSubmit" => Phase::Working,
        "SessionEnd" => Phase::Idle,
        _ => return None,
    };
    Some(Told { session: raw_session.chars().take(100).collect(), project: v.get("cwd").and_then(Value::as_str).map(project).unwrap_or_default(), phase, window: 0, unsure: false })
}

fn is_ours(h: &Value) -> bool {
    h.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(FLAG))
}

/// Whether settings.json already has any hook command of ours.
pub fn attached(m: &Map<String, Value>) -> bool {
    let Some(hooks) = m.get("hooks").and_then(Value::as_object) else { return false };
    hooks.values().filter_map(Value::as_array).flatten().filter_map(|g| g.get("hooks")?.as_array()).flatten().any(is_ours)
}

/// Install our hooks after any existing ones. Returns false without changing anything on bad shapes.
pub fn attach(m: &mut Map<String, Value>, command: &str) -> bool {
    if let Some(h) = m.get("hooks") {
        let Some(obj) = h.as_object() else { return false };
        if EVENTS.iter().any(|&e| obj.get(e).is_some_and(|v| !v.is_array())) {
            return false;
        }
    }
    detach(m);
    let Some(hooks) = m.entry("hooks").or_insert_with(|| Value::Object(Map::new())).as_object_mut() else { return false };
    for &event in EVENTS {
        let handler = if event == "SessionEnd" { json!({"type": "command", "command": command, "timeout": 10}) } else { json!({"type": "command", "command": command, "async": true, "timeout": 10}) };
        let mut group = Map::new();
        if event == "Notification" {
            group.insert("matcher".into(), Value::String(NOTIFY_MATCHER.into()));
        }
        group.insert("hooks".into(), Value::Array(vec![handler]));
        if let Some(arr) = hooks.entry(event).or_insert_with(|| Value::Array(Vec::new())).as_array_mut() {
            arr.push(Value::Object(group));
        }
    }
    true
}

/// Remove only our hook handlers and any containers that became empty because of it.
pub fn detach(m: &mut Map<String, Value>) {
    let Some(hooks) = m.get_mut("hooks").and_then(Value::as_object_mut) else { return };
    let mut empty_events = Vec::new();
    let mut any_removed = false;
    for (event, val) in hooks.iter_mut() {
        let Some(groups) = val.as_array_mut() else { continue };
        let had_groups = !groups.is_empty();
        let mut event_removed = false;
        groups.retain_mut(|g| {
            let Some(list) = g.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
            let before = list.len();
            list.retain(|h| !is_ours(h));
            if list.len() < before {
                event_removed = true;
                !list.is_empty()
            } else {
                true
            }
        });
        if event_removed {
            any_removed = true;
            if had_groups && groups.is_empty() {
                empty_events.push(event.clone());
            }
        }
    }
    for event in empty_events {
        hooks.shift_remove(&event);
    }
    if any_removed && hooks.is_empty() {
        m.shift_remove("hooks");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn hear_all_events() {
        let p = |s: &str| hear(s).map(|t| t.phase);
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"PermissionRequest","tool_name":"Bash"}"#), Some(Phase::Approval));
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"PermissionRequest","tool_name":"AskUserQuestion"}"#), Some(Phase::Question));
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"Notification","notification_type":"permission_prompt"}"#), Some(Phase::Approval));
        for kind in ["elicitation_dialog", "elicitation_url_dialog", "agent_needs_input"] {
            assert_eq!(p(&format!(r#"{{"session_id":"s1","hook_event_name":"Notification","notification_type":"{kind}"}}"#)), Some(Phase::Question), "{kind}");
        }
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"Notification","notification_type":"idle_prompt"}"#), None);
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"Stop"}"#), Some(Phase::Done));
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"Stop","agent_id":"sub-1"}"#), None);
        for kind in ["subagent", "workflow", "teammate", "cloud session"] {
            assert_eq!(p(&format!(r#"{{"session_id":"s1","hook_event_name":"Stop","background_tasks":[{{"type":"{kind}"}}]}}"#)), Some(Phase::Working), "{kind}");
        }
        for kind in ["shell", "monitor"] {
            assert_eq!(p(&format!(r#"{{"session_id":"s1","hook_event_name":"Stop","background_tasks":[{{"type":"{kind}"}}]}}"#)), Some(Phase::Done), "{kind}");
        }
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"StopFailure"}"#), Some(Phase::Failed));
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"UserPromptSubmit"}"#), Some(Phase::Working));
        assert_eq!(p(r#"{"session_id":"s1","hook_event_name":"SessionEnd"}"#), Some(Phase::Idle));
        assert_eq!(p("\u{feff}{\"session_id\":\"s1\",\"hook_event_name\":\"Stop\"}"), Some(Phase::Done));
    }

    #[test]
    fn hear_garbage_and_limits() {
        for bad in ["", "{", "null", "[]", r#"{"hook_event_name":"Stop"}"#, r#"{"session_id":"","hook_event_name":"Stop"}"#, r#"{"session_id":"s1","hook_event_name":"Unknown"}"#] {
            assert_eq!(hear(bad), None, "{bad}");
        }
        let long_id = "x".repeat(120);
        let t = hear(&format!(r#"{{"session_id":"{long_id}","hook_event_name":"Stop"}}"#)).unwrap();
        assert_eq!(t.session.len(), 100);
        assert_eq!(t.window, 0);
    }

    #[test]
    fn project_names() {
        let proj = |cwd: &str| hear(&json!({"session_id": "s1", "cwd": cwd, "hook_event_name": "Stop"}).to_string()).unwrap().project;
        assert_eq!(proj("/home/user/smooth"), "smooth");
        assert_eq!(proj("/home/user/smooth///"), "smooth");
        assert_eq!(proj(r"C:\Users\me\smooth\"), "smooth");
        assert_eq!(proj(r"C:\Users\me\smooth/\/"), "smooth");
        assert_eq!(proj("/"), "");
        assert_eq!(proj(""), "");
        assert_eq!(proj(&format!("/a/{}", "p".repeat(80))).len(), 60);
        assert_eq!(hear(r#"{"session_id":"s1","hook_event_name":"Stop"}"#).unwrap().project, "");
    }

    #[test]
    fn attach_and_detach_roundtrip() {
        let cmd = "smooth.exe --claude-hook";
        let cases = [
            obj(json!({})),
            obj(json!({
                "theme": "dark",
                "hooks": {
                    "Stop": [{"matcher": "*", "hooks": [{"type": "command", "command": "echo hi"}]}],
                    "Notification": [{"hooks": [{"type": "command", "command": "notify"}]}]
                }
            })),
            obj(json!({
                "hooks": {
                    "Other": "not-an-array",
                    "EmptyEvent": [],
                    "Stop": [{"hooks": []}, 42, {"hooks": "weird"}]
                }
            })),
        ];
        for orig in cases {
            let mut m = orig.clone();
            assert!(!attached(&m));
            assert!(attach(&mut m, cmd));
            assert!(attached(&m));
            let once = m.clone();
            assert!(attach(&mut m, cmd));
            assert_eq!(m, once);
            // SessionEnd omits async; Notification includes matcher.
            let se = &m["hooks"]["SessionEnd"].as_array().unwrap().last().unwrap()["hooks"][0];
            assert!(se.get("async").is_none());
            assert_eq!(m["hooks"]["Notification"].as_array().unwrap().last().unwrap()["matcher"], NOTIFY_MATCHER);
            detach(&mut m);
            assert!(!attached(&m));
            assert_eq!(m, orig);
        }
    }

    #[test]
    fn attach_refuses_wrong_shapes() {
        let cmd = "smooth.exe --claude-hook";
        for bad in [obj(json!({"hooks": "nope"})), obj(json!({"hooks": 123})), obj(json!({"hooks": {"Stop": "nope"}})), obj(json!({"hooks": {"SessionEnd": {}}}))] {
            let mut m = bad.clone();
            assert!(!attach(&mut m, cmd));
            assert_eq!(m, bad);
        }
    }
}
