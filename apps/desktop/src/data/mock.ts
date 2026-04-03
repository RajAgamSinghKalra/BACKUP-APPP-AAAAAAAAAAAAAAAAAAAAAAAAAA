import type { BackupDevice, SetupStage } from "@/types";

export const setupStages: SetupStage[] = [
  {
    id: "workspace",
    title: "Name the workspace",
    description:
      "Capture environment identity, recovery owner, and the first protected site.",
    owner: "Platform admin",
    eta: "5 min",
    status: "complete",
  },
  {
    id: "storage",
    title: "Attach storage target",
    description:
      "Register object storage or immutable vault endpoints and validate retention reachability.",
    owner: "Infrastructure",
    eta: "12 min",
    status: "active",
  },
  {
    id: "policy",
    title: "Draft default policies",
    description:
      "Define backup frequency, retention windows, encryption, and restore verification cadence.",
    owner: "Operations",
    eta: "10 min",
    status: "planned",
  },
  {
    id: "enrollment",
    title: "Enroll first devices",
    description:
      "Issue installer tokens for endpoints and appliances, then confirm heartbeat and first snapshot.",
    owner: "Endpoint team",
    eta: "15 min",
    status: "planned",
  },
];

export const devices: BackupDevice[] = [
  {
    id: "dc-01",
    name: "Vault Edge DC-01",
    site: "Primary datacenter",
    status: "healthy",
    protectedWorkloads: 42,
    recoveryPointObjective: "15 min",
    replicationLag: "2 min",
    lastBackup: "4 min ago",
    alert: "Verification passed in the latest nightly drill.",
    nextAction: "Promote this profile as the default blueprint.",
  },
  {
    id: "branch-07",
    name: "Branch Gateway 07",
    site: "Bengaluru office",
    status: "warning",
    protectedWorkloads: 18,
    recoveryPointObjective: "30 min",
    replicationLag: "21 min",
    lastBackup: "28 min ago",
    alert: "Replication lag exceeded target after bandwidth contention.",
    nextAction: "Tune throttling and confirm WAN reserve window.",
  },
  {
    id: "laptop-ring",
    name: "Executive Laptop Ring",
    site: "Mobile workforce",
    status: "warning",
    protectedWorkloads: 26,
    recoveryPointObjective: "60 min",
    replicationLag: "39 min",
    lastBackup: "43 min ago",
    alert: "Two devices have not rotated encryption material this week.",
    nextAction: "Trigger key refresh during next online check-in.",
  },
  {
    id: "dr-site",
    name: "Recovery Site Replica",
    site: "Secondary region",
    status: "offline",
    protectedWorkloads: 11,
    recoveryPointObjective: "10 min",
    replicationLag: "No link",
    lastBackup: "3 h ago",
    alert: "Replica tunnel is offline and restore copy is stale.",
    nextAction:
      "Escalate circuit recovery and run an integrity sweep after reconnect.",
  },
];
