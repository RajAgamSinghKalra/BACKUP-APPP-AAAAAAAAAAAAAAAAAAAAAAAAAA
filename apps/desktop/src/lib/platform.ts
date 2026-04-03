import { invoke } from "@tauri-apps/api/core";
import {
  fromBootstrapRepositoryTransportResponse,
  toBootstrapRepositoryTransportRequest,
  type BootstrapRepositoryRequest,
  type BootstrapRepositoryResponse,
  type BootstrapRepositoryTransportResponse,
} from "@/lib/contracts";
import type { PlatformSnapshot } from "@/types";

export const fallbackPlatformSnapshot: PlatformSnapshot = {
  appName: "Backup Platform Desktop",
  environment: "development",
  deviceCount: 4,
  healthyDevices: 1,
  degradedDevices: 3,
  repositoryRoot: null,
};

export async function loadPlatformSnapshot(): Promise<PlatformSnapshot> {
  try {
    return await invoke<PlatformSnapshot>("platform_snapshot");
  } catch {
    return fallbackPlatformSnapshot;
  }
}

export async function bootstrapRepository(
  request: BootstrapRepositoryRequest,
): Promise<BootstrapRepositoryResponse> {
  const response = await invoke<BootstrapRepositoryTransportResponse>(
    "bootstrap_repository",
    {
      request: toBootstrapRepositoryTransportRequest(request),
    },
  );

  return fromBootstrapRepositoryTransportResponse(response);
}
