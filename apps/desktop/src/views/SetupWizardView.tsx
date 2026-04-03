import { useMemo, useState } from "react";
import { StatusBadge } from "@/components/StatusBadge";
import {
  createBootstrapRepositoryRequest,
  type BootstrapRepositoryResponse,
} from "@/lib/contracts";
import { bootstrapRepository } from "@/lib/platform";
import type { SetupStage } from "@/types";

type SetupWizardViewProps = {
  stages: SetupStage[];
};

const checklist = [
  {
    title: "Immutable target handshake",
    description:
      "Verify credentials, retention lock, and expected throughput before enabling policy assignment.",
  },
  {
    title: "Policy blueprint",
    description:
      "Seed retention, snapshot cadence, encryption defaults, and restore verification windows.",
  },
  {
    title: "Enrollment token flow",
    description:
      "Prepare install links, scoped join tokens, and a first-run validation sequence for new devices.",
  },
];

export function SetupWizardView({ stages }: SetupWizardViewProps) {
  const [repositoryRoot, setRepositoryRoot] = useState("D:/backup");
  const [volumeGuid, setVolumeGuid] = useState("{select-volume-guid}");
  const [driveLabel, setDriveLabel] = useState("Backup Drive");
  const [telemetryOptIn, setTelemetryOptIn] = useState(false);
  const [bootstrapResult, setBootstrapResult] =
    useState<BootstrapRepositoryResponse | null>(null);
  const [status, setStatus] = useState<string>(
    "Waiting for repository bootstrap.",
  );

  const canBootstrap = useMemo(() => {
    return repositoryRoot.trim().length > 0 && volumeGuid.trim().length > 0;
  }, [repositoryRoot, volumeGuid]);

  async function onBootstrap() {
    setStatus("Bootstrapping repository...");
    try {
      const result = await bootstrapRepository(
        createBootstrapRepositoryRequest({
          repositoryRoot,
          volumeGuid,
          driveLabel: driveLabel.trim(),
          maxRepositoryBytes: 0n,
          telemetryOptIn,
        }),
      );
      setBootstrapResult(result);
      setStatus(
        `Repository ready at ${result.repository?.repositoryRoot ?? repositoryRoot}`,
      );
    } catch (error) {
      setStatus(
        error instanceof Error
          ? error.message
          : "Repository bootstrap failed. Check the Tauri backend logs.",
      );
    }
  }

  return (
    <section className="view-grid">
      <article className="setup-card panel">
        <p className="section-label">Guided setup</p>
        <h3 className="section-title">Launch the first backup workspace</h3>
        <p className="section-copy">
          The setup view is intentionally structured as an operator checklist so
          backend APIs can later replace the mock steps without changing the
          shell.
        </p>

        <div className="timeline">
          {stages.map((stage, index) => (
            <article key={stage.id} className="timeline-step">
              <div className="timeline-step__index">{index + 1}</div>
              <div>
                <div className="timeline-step__meta">
                  <span>{stage.owner}</span>
                  <span>{stage.eta}</span>
                </div>
                <h4>{stage.title}</h4>
                <p>{stage.description}</p>
                <div className="setup-actions">
                  <StatusBadge tone={stage.status}>
                    {stage.status === "complete"
                      ? "Completed"
                      : stage.status === "active"
                        ? "In progress"
                        : "Queued"}
                  </StatusBadge>
                </div>
              </div>
            </article>
          ))}
        </div>

        <div className="setup-list">
          <article className="setup-list__item">
            <p className="setup-card__meta">Repository bootstrap</p>
            <h4>Choose the backup drive root</h4>
            <p>
              This shell now calls into the shared Rust repository bootstrap
              path. The Windows service will later own the same operation.
            </p>
            <label className="form-field">
              <span>Repository root</span>
              <input
                value={repositoryRoot}
                onChange={(event) => setRepositoryRoot(event.target.value)}
                placeholder="D:/backup"
                type="text"
              />
            </label>
            <label className="form-field">
              <span>Volume GUID</span>
              <input
                value={volumeGuid}
                onChange={(event) => setVolumeGuid(event.target.value)}
                placeholder="{volume-guid}"
                type="text"
              />
            </label>
            <label className="form-field">
              <span>Drive label</span>
              <input
                value={driveLabel}
                onChange={(event) => setDriveLabel(event.target.value)}
                placeholder="Backup Drive"
                type="text"
              />
            </label>
            <label className="form-field form-field--checkbox">
              <input
                checked={telemetryOptIn}
                onChange={(event) => setTelemetryOptIn(event.target.checked)}
                type="checkbox"
              />
              <span>Enable opt-in local diagnostics metadata</span>
            </label>
            <div className="setup-actions">
              <button
                className="button-primary"
                disabled={!canBootstrap}
                onClick={() => {
                  void onBootstrap();
                }}
                type="button"
              >
                Create repository
              </button>
            </div>
            <p className="setup-status">{status}</p>
            {bootstrapResult ? (
              <p className="setup-card__meta">
                Repository ID: {bootstrapResult.repository?.repositoryId}
              </p>
            ) : null}
          </article>
        </div>
      </article>

      <aside className="setup-card panel panel--accent">
        <p className="section-label">Readiness checklist</p>
        <h3 className="section-title">
          What this app shell is ready to support
        </h3>
        <p className="section-copy">
          The frontend is arranged around the core flows the production desktop
          app will need from day one.
        </p>

        <div className="setup-list">
          {checklist.map((item) => (
            <article key={item.title} className="setup-list__item">
              <p className="setup-card__meta">Planned integration point</p>
              <h4>{item.title}</h4>
              <p>{item.description}</p>
            </article>
          ))}
        </div>

        <div className="setup-actions">
          <button className="button-primary" type="button">
            Continue onboarding
          </button>
          <button className="button-secondary" type="button">
            Review defaults
          </button>
        </div>
      </aside>
    </section>
  );
}
