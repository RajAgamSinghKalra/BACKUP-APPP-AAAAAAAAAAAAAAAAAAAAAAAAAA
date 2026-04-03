import assert from "node:assert/strict";
import test from "node:test";
import {
  createBootstrapRepositoryRequest,
  fromBootstrapRepositoryTransportResponse,
  toBootstrapRepositoryTransportRequest,
} from "./contracts.js";

test("createBootstrapRepositoryRequest builds the canonical proto payload", () => {
  const request = createBootstrapRepositoryRequest({
    volumeGuid: "{volume-guid}",
    driveLabel: "Backup Drive",
    repositoryRoot: "D:/backup",
    maxRepositoryBytes: 4096n,
    telemetryOptIn: true,
  });

  assert.equal(request.config?.volumeGuid, "{volume-guid}");
  assert.equal(request.config?.driveLabel, "Backup Drive");
  assert.equal(request.config?.repositoryRoot, "D:/backup");
  assert.equal(request.config?.maxRepositoryBytes, 4096n);
  assert.equal(request.config?.telemetryOptIn, true);
});

test("toBootstrapRepositoryTransportRequest narrows proto fields to JSON-safe bridge data", () => {
  const request = createBootstrapRepositoryRequest({
    volumeGuid: "{volume-guid}",
    driveLabel: "Backup Drive",
    repositoryRoot: "D:/backup",
    maxRepositoryBytes: 4096n,
    telemetryOptIn: false,
  });

  assert.deepEqual(toBootstrapRepositoryTransportRequest(request), {
    config: {
      volumeGuid: "{volume-guid}",
      driveLabel: "Backup Drive",
      repositoryRoot: "D:/backup",
      maxRepositoryBytes: 4096,
      telemetryOptIn: false,
    },
  });
});

test("toBootstrapRepositoryTransportRequest rejects bigint values outside the JSON-safe range", () => {
  const request = createBootstrapRepositoryRequest({
    volumeGuid: "{volume-guid}",
    driveLabel: "Backup Drive",
    repositoryRoot: "D:/backup",
    maxRepositoryBytes: BigInt(Number.MAX_SAFE_INTEGER) + 1n,
    telemetryOptIn: false,
  });

  assert.throws(
    () => toBootstrapRepositoryTransportRequest(request),
    /JSON-safe range/,
  );
});

test("fromBootstrapRepositoryTransportResponse restores canonical proto field types", () => {
  const response = fromBootstrapRepositoryTransportResponse({
    repository: {
      repositoryId: "repo-123",
      repositoryRoot: "D:/backup",
      volumeGuid: "{volume-guid}",
      driveLabel: "Backup Drive",
      maxRepositoryBytes: "8192",
      createdAt: {
        seconds: "1700000000",
        nanos: 123456789,
      },
      deviceCount: 2,
      snapshotCount: 6,
    },
  });

  assert.equal(response.repository?.repositoryId, "repo-123");
  assert.equal(response.repository?.repositoryRoot, "D:/backup");
  assert.equal(response.repository?.volumeGuid, "{volume-guid}");
  assert.equal(response.repository?.driveLabel, "Backup Drive");
  assert.equal(response.repository?.maxRepositoryBytes, 8192n);
  assert.equal(response.repository?.createdAt?.seconds, 1700000000n);
  assert.equal(response.repository?.createdAt?.nanos, 123456789);
  assert.equal(response.repository?.deviceCount, 2);
  assert.equal(response.repository?.snapshotCount, 6);
});
