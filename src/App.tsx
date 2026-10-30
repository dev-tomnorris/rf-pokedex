import { useEffect, useMemo, useRef, useState } from "react";
import sampleJsonl from "./fixtures/sample-observations.jsonl?raw";
import emptyJsonl from "./fixtures/empty.jsonl?raw";
import { parseSyntheticJsonl } from "./fixtureParser";
import { formatObservationDate } from "./formatDate";
import type { NormalizedObservation, ParseResult } from "./types";

type View = "explore" | "collection" | "journal";

function SourceBadge() {
  return (
    <span className="source-badge">
      <span className="source-dot" />
      Synthetic demo
    </span>
  );
}

function App() {
  const [view, setView] = useState<View>("explore");
  const [result, setResult] = useState<ParseResult | null>(null);
  const [selected, setSelected] = useState<NormalizedObservation | null>(null);
  const [loading, setLoading] = useState(false);

  const loadFixture = (fixture: string = sampleJsonl) => {
    setLoading(true);
    window.setTimeout(() => {
      setResult(parseSyntheticJsonl(fixture));
      setLoading(false);
      setView("explore");
    }, 220);
  };

  const observations = result?.observations ?? [];
  const issues = result?.issues ?? [];
  const models = useMemo(
    () => [...new Set(observations.map((item) => item.model).filter(Boolean))],
    [observations],
  );

  return (
    <div className="app-shell">
      <aside className="rail">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            ◒
          </div>
          <div>
            <strong>RF Pokédex</strong>
            <span>field notes / 001</span>
          </div>
        </div>

        <div className="rail-kicker">Workspace</div>
        <nav aria-label="Primary navigation" className="nav-list">
          <NavItem
            active={view === "explore"}
            onClick={() => setView("explore")}
            icon="⌁"
            label="Explore"
            count={result ? observations.length : undefined}
          />
          <NavItem
            active={view === "collection"}
            onClick={() => setView("collection")}
            icon="✦"
            label="Collection"
            count={result ? models.length : undefined}
          />
          <NavItem
            active={view === "journal"}
            onClick={() => setView("journal")}
            icon="▤"
            label="Journal"
          />
        </nav>

        <div className="rail-spacer" />
        <div className="rail-note">
          <span className="tiny-status" /> Offline workspace
          <br />
          <small>No telemetry · no accounts</small>
        </div>
        <div className="version">
          P0 FOUNDATION <span>0.1.0</span>
        </div>
      </aside>

      <main className="main-content">
        <header className="topbar">
          <div className="breadcrumb">
            RF POKÉDEX <span>/</span> {view.toUpperCase()}
          </div>
          <div className="topbar-right">
            <span className="no-hardware">
              <span className="status-ring" /> No receiver connected
            </span>
          </div>
        </header>

        {view === "explore" && (
          <Explore
            result={result}
            observations={observations}
            issues={issues}
            loading={loading}
            onLoad={() => loadFixture()}
            onSelect={setSelected}
          />
        )}
        {view === "collection" && (
          <Collection
            observations={observations}
            onLoad={() => loadFixture()}
            onSelect={setSelected}
          />
        )}
        {view === "journal" && (
          <Journal
            result={result}
            onLoad={() => loadFixture()}
            onLoadEmpty={() => loadFixture(emptyJsonl)}
          />
        )}
      </main>

      {selected && (
        <ObservationDetail
          observation={selected}
          onClose={() => setSelected(null)}
        />
      )}
    </div>
  );
}

function NavItem({
  active,
  onClick,
  icon,
  label,
  count,
}: {
  active: boolean;
  onClick: () => void;
  icon: string;
  label: string;
  count?: number;
}) {
  return (
    <button
      className={`nav-item ${active ? "active" : ""}`}
      onClick={onClick}
      aria-current={active ? "page" : undefined}
    >
      <span className="nav-icon">{icon}</span>
      <span>{label}</span>
      {count !== undefined && <span className="nav-count">{count}</span>}
    </button>
  );
}

function Explore({
  result,
  observations,
  issues,
  loading,
  onLoad,
  onSelect,
}: {
  result: ParseResult | null;
  observations: NormalizedObservation[];
  issues: ParseResult["issues"];
  loading: boolean;
  onLoad: () => void;
  onSelect: (item: NormalizedObservation) => void;
}) {
  return (
    <div className="page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">OFFLINE EXPEDITION / 01</p>
          <h1>Explore the unknown.</h1>
          <p className="lede">
            Tune into a small, honest workspace for noticing patterns and
            keeping the evidence close.
          </p>
        </div>
        <div className="heading-mark" aria-hidden="true">
          <span>FIELD SCANNER</span>
          <b>◌</b>
        </div>
      </div>

      <div className="notice">
        <div className="notice-icon">i</div>
        <div>
          <strong>
            Live SDR integration is planned for the next milestone.
          </strong>
          <p>
            This workspace has no receiver access. The sample below is synthetic
            fixture data, not a radio reception.
          </p>
        </div>
      </div>

      <section className="source-grid" aria-label="Expedition sources">
        <article className="source-card sample-card">
          <div className="card-top">
            <span className="source-symbol">✦</span>
            <span className="available">AVAILABLE</span>
          </div>
          <h2>Sample expedition</h2>
          <p>
            Walk through a deterministic set of fictional observations and their
            validation trail.
          </p>
          <button
            className="primary-button"
            onClick={onLoad}
            disabled={loading}
          >
            {loading
              ? "Reading fixture…"
              : result
                ? "Replay sample expedition"
                : "Open sample expedition"}
            <span>→</span>
          </button>
          <div className="card-foot">
            <SourceBadge />
            <span>read-only · local JSONL</span>
          </div>
        </article>

        <article className="source-card disabled-card">
          <div className="card-top">
            <span className="source-symbol muted">⌁</span>
            <span className="planned">COMING IN P1</span>
          </div>
          <h2>Live SDR</h2>
          <p>
            Receiver selection, supervised decoding, and measured observations
            will arrive in a later milestone.
          </p>
          <button className="secondary-button" disabled>
            Not available yet <span>↗</span>
          </button>
          <div className="card-foot">
            <span className="muted-text">No device detection in P0</span>
          </div>
        </article>
      </section>

      {result ? (
        <section className="results-section">
          <div className="section-heading">
            <div>
              <p className="eyebrow">REPLAY OUTPUT</p>
              <h2>
                Observations{" "}
                <span className="heading-count">{observations.length}</span>
              </h2>
            </div>
            <SourceBadge />
          </div>
          <div className="result-layout">
            <div className="observation-list">
              {observations.length ? (
                observations.map((item) => (
                  <ObservationCard
                    key={item.line_number}
                    observation={item}
                    onClick={() => onSelect(item)}
                  />
                ))
              ) : (
                <EmptyState
                  title="No observations in this fixture"
                  text="The file was read successfully, but it contained no valid observation objects."
                />
              )}
            </div>
            <ValidationTrail issues={issues} />
          </div>
        </section>
      ) : (
        <EmptyState
          title="Your expedition log is quiet"
          text="Choose the synthetic sample above to start a guided, offline walkthrough. Nothing here implies a live signal."
          compact
        />
      )}
    </div>
  );
}

function ValidationTrail({ issues }: { issues: ParseResult["issues"] }) {
  return (
    <div className="quality-panel">
      <p className="eyebrow">VALIDATION TRAIL</p>
      <div className="quality-number">
        {issues.length.toString().padStart(2, "0")}
      </div>
      <strong>rejected input line{issues.length === 1 ? "" : "s"}</strong>
      <p>
        Malformed lines remain reviewable issues and are never promoted to
        observations.
      </p>
      {issues.length ? (
        issues.map((issue) => (
          <div className="issue" key={issue.line_number}>
            <span>Line {issue.line_number} · rejected</span>
            <p>{issue.message}</p>
            <code>{issue.raw_line}</code>
          </div>
        ))
      ) : (
        <div className="issue issue-empty">
          No validation issues in this fixture.
        </div>
      )}
    </div>
  );
}

function ObservationCard({
  observation,
  onClick,
}: {
  observation: NormalizedObservation;
  onClick: () => void;
}) {
  const fieldCount = Object.keys(observation.raw).length;

  return (
    <button className="observation-card" onClick={onClick}>
      <div className="obs-index">
        {String(observation.line_number).padStart(2, "0")}
      </div>
      <div className="obs-main">
        <div className="obs-title">
          <strong>{observation.model ?? "Unlabeled observation"}</strong>
          <span>{formatObservationDate(observation.observed_at)}</span>
        </div>
        <div className="obs-fields">
          <span>
            {observation.channel !== undefined
              ? `Channel ${observation.channel}`
              : "Channel unknown"}
          </span>
          <span>
            {observation.temperature_c !== undefined
              ? `${observation.temperature_c} °C`
              : "Temperature unknown"}
          </span>
          <span>{fieldCount} raw fields</span>
        </div>
      </div>
      <span className="obs-arrow">↗</span>
    </button>
  );
}

function Collection({
  observations,
  onLoad,
  onSelect,
}: {
  observations: NormalizedObservation[];
  onLoad: () => void;
  onSelect: (item: NormalizedObservation) => void;
}) {
  const items = [
    ...new Map(
      observations
        .filter((item) => item.model)
        .map((item) => [item.model, item]),
    ).values(),
  ];

  return (
    <div className="page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">CURATED FIELD NOTES</p>
          <h1>Collection.</h1>
          <p className="lede">
            A specimen shelf for discoveries to earn their context. This first
            shelf contains sample material only.
          </p>
        </div>
      </div>
      {items.length ? (
        <div className="collection-grid">
          {items.map((item, index) => (
            <button
              className="discovery-card"
              key={item.model}
              onClick={() => onSelect(item)}
            >
              <div className="discovery-orbit">
                <span>SPECIMEN {String(index + 1).padStart(2, "0")}</span>
                <b>✦</b>
              </div>
              <SourceBadge />
              <div className="specimen-number">
                #{String(index + 1).padStart(3, "0")}
              </div>
              <h2>{item.model}</h2>
              <p>Fictional fixture entity · not a device identification</p>
              <div className="discovery-meta">
                <span>1 sample family</span>
                <span>›</span>
              </div>
            </button>
          ))}
        </div>
      ) : (
        <EmptyState
          title="The collection is waiting"
          text="Open the sample expedition in Explore to place explicitly synthetic discoveries on this shelf."
          action="Open Explore"
          onAction={onLoad}
        />
      )}
    </div>
  );
}

function Journal({
  result,
  onLoad,
  onLoadEmpty,
}: {
  result: ParseResult | null;
  onLoad: () => void;
  onLoadEmpty: () => void;
}) {
  return (
    <div className="page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">EXPEDITION LOG</p>
          <h1>Journal.</h1>
          <p className="lede">
            Sessions stay understandable when the quiet attempts count too.
          </p>
        </div>
      </div>
      <section className="journal-sheet">
        <div className="journal-header">
          <div className="journal-symbol">◒</div>
          <div>
            {result && <SourceBadge />}
            <h2>
              {result ? "Sample expedition / replayed" : "No expeditions yet"}
            </h2>
            <p>
              {result
                ? "Read-only in-memory session summary"
                : "Your first session will appear here after a local fixture is opened."}
            </p>
          </div>
          <span className={`session-state ${result ? "complete" : "idle"}`}>
            {result ? "REVIEWABLE" : "IDLE"}
          </span>
        </div>
        <div className="stats-row">
          <Stat
            label="Valid observations"
            value={result ? result.observations.length : "—"}
          />
          <Stat
            label="Validation issues"
            value={result ? result.issues.length : "—"}
            warning={Boolean(result?.issues.length)}
          />
          <Stat label="Source" value={result ? "Synthetic" : "—"} />
          <Stat label="Persistence" value="P0 · memory" />
        </div>
        <div className="journal-note">
          <span>↳</span>
          <p>
            {result
              ? "This session did not contact a receiver, execute a decoder, or create a capture. It parsed local JSONL fixture content only."
              : "No receiver is connected. The sample path is deliberately offline and does not claim radio activity."}
          </p>
        </div>
      </section>
      <div className="journal-actions">
        <button className="primary-button" onClick={onLoad}>
          {result ? "Replay session" : "Open sample expedition"} <span>→</span>
        </button>
        <button className="text-button" onClick={onLoadEmpty}>
          Preview empty fixture
        </button>
      </div>
    </div>
  );
}

function Stat({
  label,
  value,
  warning = false,
}: {
  label: string;
  value: string | number;
  warning?: boolean;
}) {
  return (
    <div className="stat">
      <span>{label}</span>
      <strong className={warning ? "warning-text" : ""}>{value}</strong>
    </div>
  );
}

function EmptyState({
  title,
  text,
  action,
  onAction,
  compact = false,
}: {
  title: string;
  text: string;
  action?: string;
  onAction?: () => void;
  compact?: boolean;
}) {
  return (
    <div className={`empty-state ${compact ? "compact" : ""}`}>
      <div className="empty-glyph">⌁</div>
      <h2>{title}</h2>
      <p>{text}</p>
      {action && onAction && (
        <button className="secondary-button" onClick={onAction}>
          {action} <span>→</span>
        </button>
      )}
    </div>
  );
}

function ObservationDetail({
  observation,
  onClose,
}: {
  observation: NormalizedObservation;
  onClose: () => void;
}) {
  const closeButtonRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    previousFocusRef.current =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    closeButtonRef.current?.focus();

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }

      if (event.key !== "Tab") return;
      const dialog = closeButtonRef.current?.closest('[role="dialog"]');
      if (!dialog) return;
      const focusable = dialog.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      );
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
      previousFocusRef.current?.focus();
    };
  }, [onClose]);

  return (
    <div className="detail-backdrop" role="presentation" onClick={onClose}>
      <aside
        className="detail-sheet"
        role="dialog"
        aria-modal="true"
        aria-labelledby="detail-title"
        aria-describedby="detail-description"
        onClick={(event) => event.stopPropagation()}
      >
        <button
          ref={closeButtonRef}
          className="close-button"
          onClick={onClose}
          aria-label="Close observation detail"
        >
          ×
        </button>
        <p className="eyebrow">
          OBSERVATION {String(observation.line_number).padStart(2, "0")}
        </p>
        <SourceBadge />
        <h2 id="detail-title">
          {observation.model ?? "Unlabeled observation"}
        </h2>
        <p id="detail-description" className="detail-lede">
          This record is an explicitly synthetic example. Its raw fields are
          shown without claiming a physical source.
        </p>
        <div className="detail-facts">
          <div>
            <span>Observed at</span>
            <strong>{formatObservationDate(observation.observed_at)}</strong>
          </div>
          <div>
            <span>Source kind</span>
            <strong>synthetic_fixture</strong>
          </div>
          <div>
            <span>Evidence status</span>
            <strong>fixture observation</strong>
          </div>
        </div>
        <div className="raw-heading">
          <p className="eyebrow">RAW FIELDS / PRESERVED</p>
          <span>{Object.keys(observation.raw).length} keys</span>
        </div>
        <pre>{JSON.stringify(observation.raw, null, 2)}</pre>
      </aside>
    </div>
  );
}

export default App;
