export type NavView = "setup" | "fleet";

export type StatusTone = "healthy" | "warning" | "offline" | "pending";

export type SetupStageStatus = "complete" | "active" | "planned";

export interface SetupStage {
  id: string;
  title: string;
  description: string;
  owner: string;
  eta: string;
  status: SetupStageStatus;
}

export interface BackupDevice {
  id: string;
  name: string;
  site: string;
  status: Exclude<StatusTone, "pending">;
  protectedWorkloads: number;
  recoveryPointObjective: string;
  replicationLag: string;
  lastBackup: string;
  alert: string;
  nextAction: string;
}

export interface PlatformSnapshot {
  appName: string;
  environment: string;
  deviceCount: number;
  healthyDevices: number;
  degradedDevices: number;
  repositoryRoot: string | null;
}
