use crate::activity;
use crate::agents;
use crate::models::{
    ActivityEvent, Agent, CeoAlert, ChecklistDoc, ChecklistItem, MorningReport, ScheduleSuggestion,
    SpiderwebEdge, SpiderwebGraph, SpiderwebNode, Studio, StudioDigest,
};
use crate::workspace::{read_json, read_workspace_snapshot};
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::path::Path;

pub const DEFAULT_STALE_DAYS: i64 = 3;
pub const DEFAULT_WINDOW_HOURS: i64 = 24;

fn parse_ts(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn read_checklist_readonly(root: &Path, studio: &Studio) -> ChecklistDoc {
    let checklist_path = root.join("studios").join(&studio.id).join("checklist.json");
    let mut doc: ChecklistDoc = if checklist_path.exists() {
        read_json(&checklist_path).unwrap_or_default()
    } else {
        ChecklistDoc::default()
    };

    for q in &studio.checklist_questions {
        let trimmed = q.trim();
        if trimmed.is_empty() {
            continue;
        }
        let exists = doc
            .items
            .iter()
            .any(|item| item.question.trim().eq_ignore_ascii_case(trimmed));
        if !exists {
            doc.items.push(ChecklistItem {
                id: format!("virtual-{}", studio.id),
                question: trimmed.to_string(),
                answer: String::new(),
                status: "open".to_string(),
                updated_by: "system".to_string(),
                updated_at: studio.updated_at.clone(),
            });
        }
    }
    doc
}

fn latest_timestamp<'a, I>(iter: I) -> Option<DateTime<Utc>>
where
    I: IntoIterator<Item = &'a str>,
{
    iter.into_iter().filter_map(parse_ts).max()
}

fn compute_health_and_glow(
    active_agents: usize,
    blocked_agents: usize,
    recent_events: usize,
    days_stale: Option<i64>,
    stale_threshold_days: i64,
) -> (String, f64) {
    if blocked_agents > 0 {
        return ("blocked".to_string(), 0.85);
    }
    if active_agents > 0 || recent_events > 0 {
        return ("active".to_string(), 1.0);
    }
    if let Some(days) = days_stale {
        if days >= stale_threshold_days {
            return ("stale".to_string(), 0.18);
        }
    }
    ("idle".to_string(), 0.55)
}

fn format_event_kind_label(kind: &str) -> String {
    match kind {
        "note.written" => "Markdown notes update".to_string(),
        "canvas.pinned" => "Canvas board curation".to_string(),
        "showcase.pinned" => "Showcase deliverable review".to_string(),
        "checklist.updated" => "Checklist check-in".to_string(),
        "agent.state_changed" | "agent.heartbeat" => "Agent status check-in".to_string(),
        "human.note" => "Studio log review".to_string(),
        other => other.replace(['.', '_'], " "),
    }
}

fn detect_recurring_patterns(
    events: &[ActivityEvent],
    studio_names: &HashMap<String, String>,
    now: DateTime<Utc>,
) -> Vec<ScheduleSuggestion> {
    let cutoff = now - Duration::days(30);
    let mut grouped: HashMap<(Option<String>, String), Vec<DateTime<Utc>>> = HashMap::new();

    for ev in events {
        if matches!(
            ev.kind.as_str(),
            "workspace.preset_changed"
                | "room.style_changed"
                | "studio.created"
                | "room.created"
                | "approval.decided"
        ) {
            continue;
        }
        if let Some(ts) = parse_ts(&ev.timestamp) {
            if ts >= cutoff {
                grouped
                    .entry((ev.studio_id.clone(), ev.kind.clone()))
                    .or_default()
                    .push(ts);
            }
        }
    }

    let mut suggestions = Vec::new();
    for ((studio_id, kind), mut times) in grouped {
        if times.len() < 3 {
            continue;
        }
        times.sort();
        let recent_7d = times
            .iter()
            .filter(|t| **t >= now - Duration::days(7))
            .count();

        let span_hours = (*times.last().unwrap() - *times.first().unwrap()).num_hours();
        let intervals = (times.len() - 1).max(1) as f64;
        let avg_hours = (span_hours as f64) / intervals;

        let cadence = if recent_7d >= 5 || avg_hours <= 30.0 {
            "daily"
        } else if avg_hours <= 96.0 {
            "every-3-days"
        } else {
            "weekly"
        };

        let studio_label = studio_id
            .as_deref()
            .and_then(|sid| studio_names.get(sid))
            .cloned()
            .unwrap_or_else(|| "Workspace".to_string());
        let label = format_event_kind_label(&kind);
        let id = format!(
            "sug-{}-{}",
            studio_id.as_deref().unwrap_or("workspace"),
            kind.replace('.', "-")
        );

        suggestions.push(ScheduleSuggestion {
            id,
            title: format!("Schedule {cadence} {label} for {studio_label}"),
            cadence: cadence.to_string(),
            reason: format!(
                "Detected {} '{}' events in the last 30 days ({} in the last 7 days).",
                times.len(),
                kind,
                recent_7d
            ),
            studio_id,
            room_id: None,
            event_kind: kind,
            occurrences: times.len(),
        });
    }

    suggestions.sort_by(|a, b| {
        b.occurrences
            .cmp(&a.occurrences)
            .then_with(|| a.id.cmp(&b.id))
    });
    suggestions
}

pub fn generate_morning_report_at(
    root: &Path,
    stale_days: i64,
    window_hours: i64,
    now: DateTime<Utc>,
) -> Result<MorningReport, String> {
    let stale_threshold = stale_days.max(1);
    let eff_window_hours = window_hours.max(1);
    let window_cutoff = now - Duration::hours(eff_window_hours);

    let snapshot = read_workspace_snapshot(root)?;
    let all_agents = agents::list_agents(root)?;
    let approvals = agents::list_approvals(root)?.items;
    let events = activity::read_events(root, None, 2000)?;

    let mut alerts: Vec<CeoAlert> = Vec::new();
    let mut studio_digests: Vec<StudioDigest> = Vec::new();

    let studio_names: HashMap<String, String> = snapshot
        .studios
        .iter()
        .map(|s| (s.studio.id.clone(), s.studio.name.clone()))
        .collect();

    // 1. Blocked agents (critical)
    let mut active_agents_total = 0usize;
    let mut blocked_agents_total = 0usize;
    for agent in &all_agents {
        if agent.approval_status == "approved" {
            if matches!(agent.state.as_str(), "working" | "researching") {
                active_agents_total += 1;
            }
            if agent.state == "blocked" {
                blocked_agents_total += 1;
                let studio_label = agent
                    .studio_id
                    .as_deref()
                    .and_then(|sid| studio_names.get(sid))
                    .cloned()
                    .unwrap_or_else(|| "Unassigned".to_string());
                let detail = if agent.status_line.trim().is_empty() {
                    "Agent is marked blocked and waiting for input.".to_string()
                } else {
                    agent.status_line.clone()
                };
                alerts.push(CeoAlert {
                    id: format!("alert-blocked-{}", agent.id),
                    severity: "critical".to_string(),
                    kind: "blocked_agent".to_string(),
                    title: format!("{} is blocked ({})", agent.name, studio_label),
                    summary: detail,
                    studio_id: agent.studio_id.clone(),
                    room_id: agent.room_id.clone(),
                    agent_id: Some(agent.id.clone()),
                    days_stale: None,
                });
            }
        }
    }

    // 2. Pending approvals (warning)
    let pending_approvals_list: Vec<_> = approvals
        .iter()
        .filter(|a| a.status == "pending")
        .collect();
    for apr in &pending_approvals_list {
        alerts.push(CeoAlert {
            id: format!("alert-approval-{}", apr.id),
            severity: "warning".to_string(),
            kind: "pending_approval".to_string(),
            title: format!("Pending approval: {}", apr.action_title),
            summary: format!("{} — {}", apr.agent_name, apr.summary),
            studio_id: apr.studio_id.clone(),
            room_id: apr.room_id.clone(),
            agent_id: Some(apr.agent_id.clone()),
            days_stale: None,
        });
    }

    // Events in recent window
    let window_events: Vec<&ActivityEvent> = events
        .iter()
        .filter(|e| parse_ts(&e.timestamp).is_some_and(|t| t >= window_cutoff))
        .collect();

    let mut open_checklist_total = 0usize;
    let mut stale_studios_total = 0usize;
    let mut suggestions = detect_recurring_patterns(&events, &studio_names, now);

    // 3. Per-studio & per-room staleness + checklist rules
    for swr in &snapshot.studios {
        let sid = &swr.studio.id;
        let studio_events: Vec<&ActivityEvent> = events
            .iter()
            .filter(|e| e.studio_id.as_deref() == Some(sid.as_str()))
            .collect();
        let studio_recent_count = window_events
            .iter()
            .filter(|e| e.studio_id.as_deref() == Some(sid.as_str()))
            .count();

        let studio_agents: Vec<&Agent> = all_agents
            .iter()
            .filter(|a| a.studio_id.as_deref() == Some(sid.as_str()) && a.approval_status == "approved")
            .collect();
        let studio_active = studio_agents
            .iter()
            .filter(|a| matches!(a.state.as_str(), "working" | "researching"))
            .count();
        let studio_blocked = studio_agents
            .iter()
            .filter(|a| a.state == "blocked")
            .count();

        let mut ts_candidates: Vec<&str> = Vec::new();
        ts_candidates.push(swr.studio.updated_at.as_str());
        for ev in &studio_events {
            ts_candidates.push(ev.timestamp.as_str());
        }
        for ag in &studio_agents {
            if let Some(ref hb) = ag.last_heartbeat {
                ts_candidates.push(hb.as_str());
            }
        }
        for rm in &swr.rooms {
            ts_candidates.push(rm.updated_at.as_str());
        }

        let last_ts = latest_timestamp(ts_candidates);
        let days_since = last_ts.map(|t| (now - t).num_days().max(0));

        if let Some(days) = days_since {
            if days >= stale_threshold && studio_active == 0 {
                stale_studios_total += 1;
                alerts.push(CeoAlert {
                    id: format!("alert-stale-studio-{sid}"),
                    severity: "warning".to_string(),
                    kind: "stale_studio".to_string(),
                    title: format!("{} has been quiet for {}d", swr.studio.name, days),
                    summary: format!(
                        "No recorded activity in {} for {} days (threshold: {}d).",
                        swr.studio.name, days, stale_threshold
                    ),
                    studio_id: Some(sid.clone()),
                    room_id: None,
                    agent_id: None,
                    days_stale: Some(days),
                });
            }
        }

        // Room staleness
        for rm in &swr.rooms {
            let room_agents: Vec<&Agent> = studio_agents
                .iter()
                .copied()
                .filter(|a| a.room_id.as_deref() == Some(rm.id.as_str()))
                .collect();
            let room_active = room_agents
                .iter()
                .filter(|a| matches!(a.state.as_str(), "working" | "researching"))
                .count();
            let mut rm_ts: Vec<&str> = vec![rm.updated_at.as_str()];
            for ev in studio_events
                .iter()
                .filter(|e| e.room_id.as_deref() == Some(rm.id.as_str()))
            {
                rm_ts.push(ev.timestamp.as_str());
            }
            for ag in &room_agents {
                if let Some(ref hb) = ag.last_heartbeat {
                    rm_ts.push(hb.as_str());
                }
            }
            if let Some(r_last) = latest_timestamp(rm_ts) {
                let r_days = (now - r_last).num_days().max(0);
                if r_days >= stale_threshold && room_active == 0 {
                    alerts.push(CeoAlert {
                        id: format!("alert-stale-room-{sid}-{}", rm.id),
                        severity: "info".to_string(),
                        kind: "stale_room".to_string(),
                        title: format!("{} / {} quiet for {}d", swr.studio.name, rm.name, r_days),
                        summary: format!(
                            "Room '{}' has had no updates for {} days.",
                            rm.name, r_days
                        ),
                        studio_id: Some(sid.clone()),
                        room_id: Some(rm.id.clone()),
                        agent_id: None,
                        days_stale: Some(r_days),
                    });
                }
            }
        }

        // Checklist checks
        let checklist = read_checklist_readonly(root, &swr.studio);
        let mut studio_open_checklist = 0usize;
        for item in &checklist.items {
            if item.status == "open" || item.status == "needs-review" {
                studio_open_checklist += 1;
                open_checklist_total += 1;
                let item_days = parse_ts(&item.updated_at).map(|t| (now - t).num_days().max(0));
                let is_stale_item = item_days.is_some_and(|d| d >= stale_threshold);
                alerts.push(CeoAlert {
                    id: format!("alert-checklist-{sid}-{}", item.id),
                    severity: if is_stale_item { "warning" } else { "info" }.to_string(),
                    kind: if is_stale_item {
                        "checklist_stale"
                    } else {
                        "checklist_open"
                    }
                    .to_string(),
                    title: format!("Checklist {}: {}", item.status, swr.studio.name),
                    summary: item.question.clone(),
                    studio_id: Some(sid.clone()),
                    room_id: None,
                    agent_id: None,
                    days_stale: item_days,
                });
            }
        }

        // Stale studio + open checklist schedule suggestion
        if studio_open_checklist > 0
            && days_since.is_some_and(|d| d >= stale_threshold)
            && !suggestions
                .iter()
                .any(|s| s.studio_id.as_deref() == Some(sid.as_str()) && s.event_kind == "checklist.updated")
        {
            suggestions.push(ScheduleSuggestion {
                id: format!("sug-checkin-{sid}"),
                title: format!("Add weekly checklist review for {}", swr.studio.name),
                cadence: "weekly".to_string(),
                reason: format!(
                    "{} has {} open checklist item(s) and has been quiet for {} days.",
                    swr.studio.name,
                    studio_open_checklist,
                    days_since.unwrap_or(stale_threshold)
                ),
                studio_id: Some(sid.clone()),
                room_id: None,
                event_kind: "checklist.updated".to_string(),
                occurrences: studio_open_checklist,
            });
        }

        let (status, _) = compute_health_and_glow(
            studio_active,
            studio_blocked,
            studio_recent_count,
            days_since,
            stale_threshold,
        );

        studio_digests.push(StudioDigest {
            studio_id: sid.clone(),
            studio_name: swr.studio.name.clone(),
            colour: swr.studio.colour.clone(),
            recent_events: studio_recent_count,
            active_agents: studio_active,
            blocked_agents: studio_blocked,
            open_checklist_items: studio_open_checklist,
            last_activity_at: last_ts.map(|t| t.to_rfc3339()),
            days_since_activity: days_since,
            status,
        });
    }

    // Sort alerts: critical -> warning -> info, then by title
    alerts.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "critical" => 0,
            "warning" => 1,
            _ => 2,
        };
        rank(&a.severity)
            .cmp(&rank(&b.severity))
            .then_with(|| a.title.cmp(&b.title))
    });

    let headline = if snapshot.studios.is_empty() {
        "No studios yet. Create a studio or run Seed Studios to populate your workspace.".to_string()
    } else {
        let mut parts: Vec<String> = Vec::new();
        parts.push(format!("{} studio(s)", snapshot.studios.len()));
        if blocked_agents_total > 0 {
            parts.push(format!("{blocked_agents_total} blocked"));
        }
        if !pending_approvals_list.is_empty() {
            parts.push(format!("{} pending approval(s)", pending_approvals_list.len()));
        }
        if stale_studios_total > 0 {
            parts.push(format!("{stale_studios_total} stale"));
        }
        parts.push(format!(
            "{} event(s) in the last {}h",
            window_events.len(),
            eff_window_hours
        ));
        parts.join(" · ")
    };

    let mut md = String::new();
    md.push_str(&format!(
        "# Morning Report ({})\n\n",
        now.format("%Y-%m-%d %H:%M UTC")
    ));
    md.push_str(&format!("{headline}\n\n"));
    md.push_str("## Studios\n");
    if studio_digests.is_empty() {
        md.push_str("- No studios configured yet.\n");
    } else {
        for d in &studio_digests {
            md.push_str(&format!(
                "- **{}** [{}] — {} recent event(s), {} active agent(s), {} open checklist item(s)\n",
                d.studio_name,
                d.status,
                d.recent_events,
                d.active_agents,
                d.open_checklist_items
            ));
        }
    }
    if !alerts.is_empty() {
        md.push_str("\n## Attention Needed\n");
        for a in alerts.iter().take(10) {
            md.push_str(&format!(
                "- [{}] **{}**: {}\n",
                a.severity.to_uppercase(),
                a.title,
                a.summary
            ));
        }
    }
    if !suggestions.is_empty() {
        md.push_str("\n## Suggested Routines\n");
        for s in suggestions.iter().take(5) {
            md.push_str(&format!("- **{}** ({}) — {}\n", s.title, s.cadence, s.reason));
        }
    }

    Ok(MorningReport {
        generated_at: now.to_rfc3339(),
        window_hours: eff_window_hours,
        stale_threshold_days: stale_threshold,
        headline,
        total_events_window: window_events.len(),
        total_studios: snapshot.studios.len(),
        total_agents: all_agents.len(),
        active_agents: active_agents_total,
        blocked_agents: blocked_agents_total,
        pending_approvals: pending_approvals_list.len(),
        open_checklist_items: open_checklist_total,
        stale_studios: stale_studios_total,
        alerts,
        suggestions,
        studio_digests,
        markdown_summary: md,
    })
}

pub fn generate_morning_report(
    root: &Path,
    stale_days: Option<i64>,
    window_hours: Option<i64>,
) -> Result<MorningReport, String> {
    generate_morning_report_at(
        root,
        stale_days.unwrap_or(DEFAULT_STALE_DAYS),
        window_hours.unwrap_or(DEFAULT_WINDOW_HOURS),
        Utc::now(),
    )
}

pub fn build_spiderweb_graph_at(
    root: &Path,
    stale_days: i64,
    now: DateTime<Utc>,
) -> Result<SpiderwebGraph, String> {
    let stale_threshold = stale_days.max(1);
    let window_cutoff = now - Duration::hours(DEFAULT_WINDOW_HOURS);

    let snapshot = read_workspace_snapshot(root)?;
    let all_agents = agents::list_agents(root)?;
    let events = activity::read_events(root, None, 2000)?;

    let recent_events_all: Vec<&ActivityEvent> = events
        .iter()
        .filter(|e| parse_ts(&e.timestamp).is_some_and(|t| t >= window_cutoff))
        .collect();

    let approved_agents: Vec<&Agent> = all_agents
        .iter()
        .filter(|a| a.approval_status == "approved")
        .collect();

    let total_active = approved_agents
        .iter()
        .filter(|a| matches!(a.state.as_str(), "working" | "researching"))
        .count();
    let total_blocked = approved_agents
        .iter()
        .filter(|a| a.state == "blocked")
        .count();
    let ceo_last = latest_timestamp(events.iter().map(|e| e.timestamp.as_str()));
    let ceo_days = ceo_last.map(|t| (now - t).num_days().max(0));
    let (ceo_health, ceo_glow) = compute_health_and_glow(
        total_active,
        total_blocked,
        recent_events_all.len(),
        ceo_days,
        stale_threshold,
    );

    let mut nodes: Vec<SpiderwebNode> = Vec::new();
    let mut edges: Vec<SpiderwebEdge> = Vec::new();

    nodes.push(SpiderwebNode {
        id: "ceo".to_string(),
        kind: "ceo".to_string(),
        label: "CEO".to_string(),
        studio_id: None,
        room_id: None,
        colour: "#247b50".to_string(),
        health: ceo_health,
        glow: ceo_glow,
        agent_count: approved_agents.len(),
        active_agent_count: total_active,
        blocked_agent_count: total_blocked,
        recent_events: recent_events_all.len(),
        last_activity_at: ceo_last.map(|t| t.to_rfc3339()),
        days_stale: ceo_days,
    });

    for swr in &snapshot.studios {
        let sid = &swr.studio.id;
        let studio_node_id = format!("studio:{sid}");
        let studio_agents: Vec<&Agent> = approved_agents
            .iter()
            .copied()
            .filter(|a| a.studio_id.as_deref() == Some(sid.as_str()))
            .collect();
        let studio_active = studio_agents
            .iter()
            .filter(|a| matches!(a.state.as_str(), "working" | "researching"))
            .count();
        let studio_blocked = studio_agents
            .iter()
            .filter(|a| a.state == "blocked")
            .count();
        let studio_recent = recent_events_all
            .iter()
            .filter(|e| e.studio_id.as_deref() == Some(sid.as_str()))
            .count();

        let mut s_ts: Vec<&str> = vec![swr.studio.updated_at.as_str()];
        for ev in events
            .iter()
            .filter(|e| e.studio_id.as_deref() == Some(sid.as_str()))
        {
            s_ts.push(ev.timestamp.as_str());
        }
        for ag in &studio_agents {
            if let Some(ref hb) = ag.last_heartbeat {
                s_ts.push(hb.as_str());
            }
        }
        let s_last = latest_timestamp(s_ts);
        let s_days = s_last.map(|t| (now - t).num_days().max(0));
        let (s_health, s_glow) = compute_health_and_glow(
            studio_active,
            studio_blocked,
            studio_recent,
            s_days,
            stale_threshold,
        );

        nodes.push(SpiderwebNode {
            id: studio_node_id.clone(),
            kind: "studio".to_string(),
            label: swr.studio.name.clone(),
            studio_id: Some(sid.clone()),
            room_id: None,
            colour: swr.studio.colour.clone(),
            health: s_health.clone(),
            glow: s_glow,
            agent_count: studio_agents.len(),
            active_agent_count: studio_active,
            blocked_agent_count: studio_blocked,
            recent_events: studio_recent,
            last_activity_at: s_last.map(|t| t.to_rfc3339()),
            days_stale: s_days,
        });

        edges.push(SpiderwebEdge {
            from: "ceo".to_string(),
            to: studio_node_id.clone(),
            health: s_health,
            glow: s_glow,
        });

        for rm in &swr.rooms {
            let room_node_id = format!("room:{sid}:{}", rm.id);
            let room_agents: Vec<&Agent> = studio_agents
                .iter()
                .copied()
                .filter(|a| a.room_id.as_deref() == Some(rm.id.as_str()))
                .collect();
            let room_active = room_agents
                .iter()
                .filter(|a| matches!(a.state.as_str(), "working" | "researching"))
                .count();
            let room_blocked = room_agents
                .iter()
                .filter(|a| a.state == "blocked")
                .count();
            let room_recent = recent_events_all
                .iter()
                .filter(|e| {
                    e.studio_id.as_deref() == Some(sid.as_str())
                        && e.room_id.as_deref() == Some(rm.id.as_str())
                })
                .count();

            let mut r_ts: Vec<&str> = vec![rm.updated_at.as_str()];
            for ev in events.iter().filter(|e| {
                e.studio_id.as_deref() == Some(sid.as_str())
                    && e.room_id.as_deref() == Some(rm.id.as_str())
            }) {
                r_ts.push(ev.timestamp.as_str());
            }
            for ag in &room_agents {
                if let Some(ref hb) = ag.last_heartbeat {
                    r_ts.push(hb.as_str());
                }
            }
            let r_last = latest_timestamp(r_ts);
            let r_days = r_last.map(|t| (now - t).num_days().max(0));
            let (r_health, r_glow) = compute_health_and_glow(
                room_active,
                room_blocked,
                room_recent,
                r_days,
                stale_threshold,
            );

            nodes.push(SpiderwebNode {
                id: room_node_id.clone(),
                kind: "room".to_string(),
                label: rm.name.clone(),
                studio_id: Some(sid.clone()),
                room_id: Some(rm.id.clone()),
                colour: swr.studio.colour.clone(),
                health: r_health.clone(),
                glow: r_glow,
                agent_count: room_agents.len(),
                active_agent_count: room_active,
                blocked_agent_count: room_blocked,
                recent_events: room_recent,
                last_activity_at: r_last.map(|t| t.to_rfc3339()),
                days_stale: r_days,
            });

            edges.push(SpiderwebEdge {
                from: studio_node_id.clone(),
                to: room_node_id,
                health: r_health,
                glow: r_glow,
            });
        }
    }

    Ok(SpiderwebGraph {
        generated_at: now.to_rfc3339(),
        stale_threshold_days: stale_threshold,
        nodes,
        edges,
    })
}

pub fn build_spiderweb_graph(
    root: &Path,
    stale_days: Option<i64>,
) -> Result<SpiderwebGraph, String> {
    build_spiderweb_graph_at(root, stale_days.unwrap_or(DEFAULT_STALE_DAYS), Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{decide_approval, join_agent, set_agent_state};
    use crate::content::add_checklist_question;
    use crate::models::{ActivityActor, Room};
    use crate::workspace::{
        create_room, create_studio, ensure_workspace_initialized, write_json_atomic,
    };
    use std::fs;

    #[test]
    fn ceo_rules_detect_stale_blocked_approvals_checklist_and_patterns() {
        let tmp = std::env::temp_dir().join(format!(
            "arachne-ceo-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_workspace_initialized(&tmp).unwrap();

        let kdp = create_studio(&tmp, "KDP".into(), "book".into(), "#247b50".into()).unwrap();
        let qa = create_room(
            &tmp,
            kdp.studio.id.clone(),
            "Editorial QA".into(),
            "Manuscript checks".into(),
        )
        .unwrap();

        let old_studio = create_studio(&tmp, "Dusty Lab".into(), "layers".into(), "#475569".into())
            .unwrap();
        let old_room = create_room(
            &tmp,
            old_studio.studio.id.clone(),
            "Archive".into(),
            "".into(),
        )
        .unwrap();

        // Backdate Dusty Lab studio.json and room.json by 6 days
        let six_days_ago = (Utc::now() - Duration::days(6)).to_rfc3339();
        let old_studio_path = tmp.join("studios/dusty-lab/studio.json");
        let mut old_s: Studio = read_json(&old_studio_path).unwrap();
        old_s.updated_at = six_days_ago.clone();
        write_json_atomic(&old_studio_path, &old_s).unwrap();

        let old_room_path = tmp.join(format!("studios/dusty-lab/rooms/{}/room.json", old_room.id));
        let mut old_r: Room = read_json(&old_room_path).unwrap();
        old_r.updated_at = six_days_ago;
        write_json_atomic(&old_room_path, &old_r).unwrap();

        // Add open checklist question to KDP
        add_checklist_question(&tmp, &kdp.studio.id, "Verify AI disclosure").unwrap();

        // Join agent 1 -> approve -> mark blocked
        let (ag1, apr1, _) = join_agent(
            &tmp,
            "KDP Editor".into(),
            "Editorial QA".into(),
            Some("kdp-editor".into()),
            Some(kdp.studio.id.clone()),
            Some(qa.id.clone()),
            None,
            None,
            None,
        )
        .unwrap();
        decide_approval(&tmp, &apr1.unwrap(), "approved", None).unwrap();
        set_agent_state(
            &tmp,
            &ag1.id,
            "blocked".into(),
            "Waiting on chapter 7 timeline decision".into(),
            None,
            None,
            Some(&ag1.token),
            true,
        )
        .unwrap();

        // Join agent 2 -> leave pending approval
        join_agent(
            &tmp,
            "KDP Scout".into(),
            "Niche Researcher".into(),
            Some("kdp-scout".into()),
            Some(kdp.studio.id.clone()),
            Some(qa.id.clone()),
            None,
            None,
            None,
        )
        .unwrap();

        // Add 3 recurring note.written events for KDP to trigger schedule suggestion
        for i in 1..=3 {
            activity::append_event(
                &tmp,
                "note.written",
                ActivityActor::human(),
                Some(kdp.studio.id.clone()),
                Some(qa.id.clone()),
                format!("Saved note #{i}"),
                None,
            )
            .unwrap();
        }

        let report = generate_morning_report(&tmp, Some(3), Some(24)).unwrap();
        assert_eq!(report.total_studios, 2);
        assert_eq!(report.blocked_agents, 1);
        assert_eq!(report.pending_approvals, 1);
        assert_eq!(report.open_checklist_items, 1);
        assert_eq!(report.stale_studios, 1);

        assert!(report.alerts.iter().any(|a| a.kind == "blocked_agent"));
        assert!(report.alerts.iter().any(|a| a.kind == "pending_approval"));
        assert!(report
            .alerts
            .iter()
            .any(|a| a.kind == "stale_studio" && a.studio_id.as_deref() == Some("dusty-lab")));
        assert!(report
            .alerts
            .iter()
            .any(|a| a.kind == "stale_room" && a.studio_id.as_deref() == Some("dusty-lab")));
        assert!(report.alerts.iter().any(|a| a.kind == "checklist_open"));
        assert!(report
            .suggestions
            .iter()
            .any(|s| s.event_kind == "note.written" && s.occurrences >= 3));
        assert!(report.markdown_summary.contains("# Morning Report"));

        // Spiderweb graph checks
        let graph = build_spiderweb_graph(&tmp, Some(3)).unwrap();
        assert!(graph.nodes.iter().any(|n| n.id == "ceo"));
        let kdp_node = graph
            .nodes
            .iter()
            .find(|n| n.id == "studio:kdp")
            .expect("kdp node");
        assert_eq!(kdp_node.health, "blocked");
        let dusty_node = graph
            .nodes
            .iter()
            .find(|n| n.id == "studio:dusty-lab")
            .expect("dusty node");
        assert_eq!(dusty_node.health, "stale");
        assert!(dusty_node.glow < 0.25);
        assert!(graph
            .edges
            .iter()
            .any(|e| e.from == "ceo" && e.to == "studio:kdp"));
        assert!(graph
            .edges
            .iter()
            .any(|e| e.from == "studio:kdp" && e.to == format!("room:kdp:{}", qa.id)));

        let _ = fs::remove_dir_all(&tmp);
    }
}
