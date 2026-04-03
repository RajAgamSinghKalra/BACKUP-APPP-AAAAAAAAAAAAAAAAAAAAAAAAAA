import { create } from "@bufbuild/protobuf";
import {
  BootstrapRepositoryRequestSchema,
  BootstrapRepositoryResponseSchema,
  RepositoryConfigSchema,
  RepositorySummarySchema,
  type BootstrapRepositoryRequest,
  type BootstrapRepositoryResponse,
  type RepositoryConfig,
  type RepositorySummary,
} from "../generated/backupdevice/v1/control_pb.js";

export type {
  BootstrapRepositoryRequest,
  BootstrapRepositoryResponse,
  RepositoryConfig,
  RepositorySummary,
} from "../generated/backupdevice/v1/control_pb.js";

type TransportInteger = bigint | number | string;

export type BootstrapRepositoryTransportRequest = {
  config?: {
    volumeGuid: string;
    driveLabel: string;
    repositoryRoot: string;
    maxRepositoryBytes?: number;
    telemetryOptIn: boolean;
  };
};

export type BootstrapRepositoryTransportResponse = {
  repository?: {
    repositoryId: string;
    repositoryRoot: string;
    volumeGuid: string;
    driveLabel: string;
    maxRepositoryBytes: TransportInteger;
    createdAt?: {
      seconds: TransportInteger;
      nanos: number;
    };
    deviceCount: number;
    snapshotCount: number;
  };
};

type BootstrapRepositoryConfigInput = Pick<
  RepositoryConfig,
  "volumeGuid" | "driveLabel" | "repositoryRoot" | "telemetryOptIn"
> & {
  maxRepositoryBytes?: bigint;
};

export function createBootstrapRepositoryRequest(
  config: BootstrapRepositoryConfigInput,
): BootstrapRepositoryRequest {
  return create(BootstrapRepositoryRequestSchema, {
    config: create(RepositoryConfigSchema, {
      volumeGuid: config.volumeGuid,
      driveLabel: config.driveLabel,
      repositoryRoot: config.repositoryRoot,
      maxRepositoryBytes: config.maxRepositoryBytes ?? 0n,
      telemetryOptIn: config.telemetryOptIn,
    }),
  });
}

export function toBootstrapRepositoryTransportRequest(
  request: BootstrapRepositoryRequest,
): BootstrapRepositoryTransportRequest {
  return {
    config: request.config
      ? {
          volumeGuid: request.config.volumeGuid,
          driveLabel: request.config.driveLabel,
          repositoryRoot: request.config.repositoryRoot,
          maxRepositoryBytes: toSafeNumber(request.config.maxRepositoryBytes),
          telemetryOptIn: request.config.telemetryOptIn,
        }
      : undefined,
  };
}

export function fromBootstrapRepositoryTransportResponse(
  response: BootstrapRepositoryTransportResponse,
): BootstrapRepositoryResponse {
  return create(BootstrapRepositoryResponseSchema, {
    repository: response.repository
      ? toRepositorySummary(response.repository)
      : undefined,
  });
}

function toRepositorySummary(
  repository: NonNullable<BootstrapRepositoryTransportResponse["repository"]>,
): RepositorySummary {
  return create(RepositorySummarySchema, {
    repositoryId: repository.repositoryId,
    repositoryRoot: repository.repositoryRoot,
    volumeGuid: repository.volumeGuid,
    driveLabel: repository.driveLabel,
    maxRepositoryBytes: toBigInt(repository.maxRepositoryBytes),
    createdAt: repository.createdAt
      ? {
          seconds: toBigInt(repository.createdAt.seconds),
          nanos: repository.createdAt.nanos,
        }
      : undefined,
    deviceCount: repository.deviceCount,
    snapshotCount: repository.snapshotCount,
  });
}

function toSafeNumber(value: bigint): number {
  if (value > BigInt(Number.MAX_SAFE_INTEGER)) {
    throw new Error(
      "maxRepositoryBytes exceeds the JSON-safe range for the current desktop invoke bridge.",
    );
  }

  return Number(value);
}

function toBigInt(value: TransportInteger): bigint {
  return typeof value === "bigint" ? value : BigInt(value);
}
