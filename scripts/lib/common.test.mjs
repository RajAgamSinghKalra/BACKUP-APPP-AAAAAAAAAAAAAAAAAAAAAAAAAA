import test from "node:test";
import assert from "node:assert/strict";
import { defaultTargets, parseTargets } from "./common.mjs";

test("uses all supported targets when no filter is provided", () => {
  assert.deepEqual([...parseTargets([])], defaultTargets);
});

test("parses a comma separated subset of supported targets", () => {
  assert.deepEqual([...parseTargets(["--targets=desktop,android"])], [
    "desktop",
    "android",
  ]);
});

test("rejects empty and unknown target filters", () => {
  assert.throws(() => parseTargets(["--targets=, "]), /at least one/);
  assert.throws(() => parseTargets(["--targets=desktop,server"]), /server/);
});
