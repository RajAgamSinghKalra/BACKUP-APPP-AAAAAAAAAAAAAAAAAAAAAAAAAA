import { StatusBadge } from "@/components/StatusBadge";
import type { BackupDevice } from "@/types";

type FleetViewProps = {
  devices: BackupDevice[];
};

export function FleetView({ devices }: FleetViewProps) {
  const healthyCount = devices.filter(
    (device) => device.status === "healthy",
  ).length;
  const warningCount = devices.filter(
    (device) => device.status === "warning",
  ).length;
  const offlineCount = devices.filter(
    (device) => device.status === "offline",
  ).length;
  const totalDevices = devices.length;

  const segments = [
    { key: "healthy", value: healthyCount },
    { key: "warning", value: warningCount },
    { key: "offline", value: offlineCount },
  ];

  return (
    <section className="view-grid">
      <article className="fleet-card panel">
        <p className="section-label">Fleet health</p>
        <h3 className="section-title">Device health and protection posture</h3>
        <p className="section-copy">
          Use this screen to surface backup freshness, replication lag, and the
          next operator action per device.
        </p>

        <div className="health-strip" aria-hidden="true">
          {segments.map((segment) => (
            <div
              key={segment.key}
              className={`health-strip__segment--${segment.key}`}
              style={{
                width: `${(segment.value / totalDevices) * 100}%`,
              }}
            />
          ))}
        </div>

        <div className="device-grid">
          {devices.map((device) => (
            <article key={device.id} className="device-card">
              <div className="device-card__header">
                <div>
                  <div className="device-card__title-row">
                    <h4>{device.name}</h4>
                    <StatusBadge tone={device.status}>
                      {device.status === "healthy"
                        ? "Healthy"
                        : device.status === "warning"
                          ? "Attention"
                          : "Offline"}
                    </StatusBadge>
                  </div>
                  <p className="device-card__site">{device.site}</p>
                </div>

                <strong>{device.id}</strong>
              </div>

              <div className="device-card__fields">
                <div className="device-field">
                  <span>Last backup</span>
                  <strong>{device.lastBackup}</strong>
                </div>
                <div className="device-field">
                  <span>Target RPO</span>
                  <strong>{device.recoveryPointObjective}</strong>
                </div>
                <div className="device-field">
                  <span>Replication lag</span>
                  <strong>{device.replicationLag}</strong>
                </div>
              </div>

              <div className="device-card__footer">
                <span>{device.protectedWorkloads} workloads protected</span>
                <span>{device.nextAction}</span>
              </div>
            </article>
          ))}
        </div>
      </article>

      <aside className="fleet-card panel">
        <p className="section-label">Risk radar</p>
        <h3 className="section-title">Immediate operator queue</h3>
        <p className="section-copy">
          Start with the highest-risk interruptions before wiring live service
          calls.
        </p>

        <ul className="alert-list">
          {devices.map((device) => (
            <li key={device.id}>
              <div>
                <strong>{device.name}</strong>
                <span>{device.alert}</span>
              </div>
              <StatusBadge tone={device.status}>
                {device.status === "healthy"
                  ? "Stable"
                  : device.status === "warning"
                    ? "Investigate"
                    : "Escalate"}
              </StatusBadge>
            </li>
          ))}
        </ul>
      </aside>
    </section>
  );
}
