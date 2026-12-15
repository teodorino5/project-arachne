import { useState } from "react";
import { MorningReport } from "../types";

interface CeoMorningReportPanelProps {
  report: MorningReport | null;
  onSelectStudio: (studioId: string, roomId?: string | null) => void;
  onOpenInbox: () => void;
}

export function CeoMorningReportPanel({
  report,
  onSelectStudio,
  onOpenInbox,
}: CeoMorningReportPanelProps) {
  const [copied, setCopied] = useState(false);
  const [showMarkdown, setShowMarkdown] = useState(false);

  if (!report) {
    return (
      <section className="card">
        <div className="section-header">
          <h2 className="section-title">CEO Morning Report</h2>
          <span className="actor-tag">Zero-cost rules engine</span>
        </div>
        <p className="feed-sub">Computing workspace report…</p>
      </section>
    );
  }

  async function handleCopy() {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(report.markdownSummary);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setShowMarkdown(true);
    }
  }

  return (
    <section className="card">
      <div className="section-header">
        <div>
          <div className="feed-title-row">
            <h2 className="section-title">CEO Morning Report</h2>
            <span className="actor-tag">Rules engine · $0</span>
          </div>
          <p className="feed-sub">{report.headline}</p>
        </div>
        <div className="row-actions">
          <button
            type="button"
            className="btn btn-sm btn-ghost"
            onClick={() => setShowMarkdown((s) => !s)}
          >
            {showMarkdown ? "Hide brief" : "View brief"}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void handleCopy()}
          >
            {copied ? "Copied" : "Copy report"}
          </button>
        </div>
      </div>

      <div className="ceo-kpi-strip">
        <div className="ceo-kpi">
          <span className="ceo-kpi-val num">{report.totalEventsWindow}</span>
          <span className="ceo-kpi-label">Events ({report.windowHours}h)</span>
        </div>
        <div className="ceo-kpi">
          <span className="ceo-kpi-val num">{report.activeAgents}</span>
          <span className="ceo-kpi-label">Active agents</span>
        </div>
        <div className="ceo-kpi">
          <span className="ceo-kpi-val num">{report.blockedAgents}</span>
          <span className="ceo-kpi-label">Blocked</span>
        </div>
        <div className="ceo-kpi">
          <span className="ceo-kpi-val num">{report.pendingApprovals}</span>
          <span className="ceo-kpi-label">Approvals</span>
        </div>
        <div className="ceo-kpi">
          <span className="ceo-kpi-val num">{report.openChecklistItems}</span>
          <span className="ceo-kpi-label">Open checklist</span>
        </div>
        <div className="ceo-kpi">
          <span className="ceo-kpi-val num">{report.staleStudios}</span>
          <span className="ceo-kpi-label">Stale (&gt;{report.staleThresholdDays}d)</span>
        </div>
      </div>

      {report.alerts.length > 0 && (
        <div className="ceo-subsection">
          <h3 className="ceo-sub-title">Alerts ({report.alerts.length})</h3>
          <ul className="ceo-alert-list">
            {report.alerts.slice(0, 6).map((alert) => (
              <li
                key={alert.id}
                className={`ceo-alert-item severity-${alert.severity}`}
              >
                <div className="ceo-alert-body">
                  <div className="ceo-alert-title">{alert.title}</div>
                  <div className="ceo-alert-summary">{alert.summary}</div>
                </div>
                <div className="row-actions">
                  {alert.kind === "pending_approval" ? (
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={onOpenInbox}
                    >
                      Review
                    </button>
                  ) : alert.studioId ? (
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost"
                      onClick={() =>
                        onSelectStudio(alert.studioId!, alert.roomId)
                      }
                    >
                      Open
                    </button>
                  ) : null}
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}

      {report.suggestions.length > 0 && (
        <div className="ceo-subsection">
          <h3 className="ceo-sub-title">
            Schedule Suggestions ({report.suggestions.length})
          </h3>
          <ul className="ceo-suggestion-list">
            {report.suggestions.slice(0, 4).map((s) => (
              <li key={s.id} className="ceo-suggestion-item">
                <div>
                  <span className="ceo-alert-title">{s.title}</span>
                  <span className="actor-tag" style={{ marginLeft: 8 }}>
                    {s.cadence}
                  </span>
                  <div className="ceo-alert-summary">{s.reason}</div>
                </div>
                {s.studioId && (
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    onClick={() => onSelectStudio(s.studioId!, s.roomId)}
                  >
                    Open
                  </button>
                )}
              </li>
            ))}
          </ul>
        </div>
      )}

      {showMarkdown && (
        <pre className="ceo-markdown-box">{report.markdownSummary}</pre>
      )}
    </section>
  );
}
