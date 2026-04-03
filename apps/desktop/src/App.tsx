import { useEffect, useState } from "react";
import { MetricCard } from "@/components/MetricCard";
import { StatusBadge } from "@/components/StatusBadge";
import { devices, setupStages } from "@/data/mock";
import { fallbackPlatformSnapshot, loadPlatformSnapshot } from "@/lib/platform";
import type { NavView, PlatformSnapshot } from "@/types";
import { FleetView } from "@/views/FleetView";
import { SetupWizardView } from "@/views/SetupWizardView";

const navigation: Array<{ id: NavView; label: string; description: string }> = [
  {
    id: "setup",
    label: "Setup Wizard",
    description: "Bootstrap storage, policies, and agent enrollment.",
  },
  {
    id: "fleet",
    label: "Device Health",
    description: "Track protection drift, failures, and recovery posture.",
  },
];

export default function App() {
  const [activeView, setActiveView] = useState<NavView>("setup");
  const [snapshot, setSnapshot] = useState<PlatformSnapshot>(
    fallbackPlatformSnapshot,
  );

  useEffect(() => {
    let mounted = true;

    void loadPlatformSnapshot().then((nextSnapshot) => {
      if (mounted) {
        setSnapshot(nextSnapshot);
      }
    });

    return () => {
      mounted = false;
    };
  }, []);

  const protectedWorkloads = devices.reduce(
    (total, device) => total + device.protectedWorkloads,
    0,
  );
  const warningCount = devices.filter(
    (device) => device.status === "warning",
  ).length;
  const offlineCount = devices.filter(
    (device) => device.status === "offline",
  ).length;

  return (
    <div className="shell">
      <aside className="sidebar panel">
        <div className="brand">
          <div className="brand__mark">BP</div>
          <div>
            <p className="eyebrow">Desktop control plane</p>
            <h1>Backup Platform</h1>
          </div>
        </div>

        <div className="sidebar__section">
          <p className="section-label">Navigation</p>
          <div className="nav-list">
            {navigation.map((item) => (
              <button
                key={item.id}
                className={`nav-card ${activeView === item.id ? "is-active" : ""}`}
                onClick={() => setActiveView(item.id)}
                type="button"
              >
                <span className="nav-card__label">{item.label}</span>
                <span className="nav-card__description">
                  {item.description}
                </span>
              </button>
            ))}
          </div>
        </div>

        <div className="sidebar__section sidebar__status">
          <p className="section-label">Shell status</p>
          <div className="status-stack">
            <div className="status-row">
              <span>Runtime</span>
              <StatusBadge tone="healthy">Tauri ready</StatusBadge>
            </div>
            <div className="status-row">
              <span>Environment</span>
              <strong>{snapshot.environment}</strong>
            </div>
            <div className="status-row">
              <span>Degraded devices</span>
              <strong>{snapshot.degradedDevices}</strong>
            </div>
          </div>
        </div>

        <div className="sidebar__footer panel panel--accent">
          <p className="section-label">Operator focus</p>
          <p className="sidebar__footer-copy">
            Start with onboarding, then move into fleet health to wire real
            device telemetry and recovery actions.
          </p>
        </div>
      </aside>

      <main className="workspace">
        <header className="hero panel">
          <div>
            <p className="eyebrow">Backup platform desktop</p>
            <h2 className="hero__title">
              A control surface for protection, drift, and recovery.
            </h2>
            <p className="hero__copy">
              This skeleton establishes the desktop shell, setup flow, and fleet
              monitoring views for the backup platform. The Rust backend exposes
              a small command surface so the React app can evolve without
              reworking the Tauri foundation.
            </p>
          </div>

          <div className="hero__snapshot">
            <div className="hero__snapshot-row">
              <span>App name</span>
              <strong>{snapshot.appName}</strong>
            </div>
            <div className="hero__snapshot-row">
              <span>Protected devices</span>
              <strong>{snapshot.deviceCount}</strong>
            </div>
            <div className="hero__snapshot-row">
              <span>Healthy</span>
              <strong>{snapshot.healthyDevices}</strong>
            </div>
            <div className="hero__snapshot-row">
              <span>Repository</span>
              <strong>{snapshot.repositoryRoot ?? "Not configured"}</strong>
            </div>
          </div>
        </header>

        <section className="metric-grid">
          <MetricCard
            label="Protected workloads"
            value={protectedWorkloads.toString()}
            detail="Databases, volumes, and endpoint datasets in the current mock fleet."
            tone="healthy"
          />
          <MetricCard
            label="Warnings"
            value={warningCount.toString()}
            detail="Devices with lagging replication, stale policies, or verification drift."
            tone="warning"
          />
          <MetricCard
            label="Offline"
            value={offlineCount.toString()}
            detail="Nodes that have dropped out of protection coverage."
            tone="offline"
          />
          <MetricCard
            label="Launch goal"
            value="90 min"
            detail="Target time to complete workspace setup and first fleet enrollment."
            tone="neutral"
          />
        </section>

        {activeView === "setup" ? (
          <SetupWizardView stages={setupStages} />
        ) : (
          <FleetView devices={devices} />
        )}
      </main>
    </div>
  );
}
