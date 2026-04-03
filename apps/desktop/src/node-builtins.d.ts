declare module "node:assert/strict" {
  type Equality = (
    actual: unknown,
    expected: unknown,
    message?: string | Error,
  ) => void;

  type Throws = (
    block: () => unknown,
    error?: RegExp | ((error: unknown) => boolean),
    message?: string | Error,
  ) => void;

  const assert: {
    equal: Equality;
    deepEqual: Equality;
    throws: Throws;
  };

  export default assert;
}

declare module "node:test" {
  type TestFn = (
    name: string,
    fn: () => void | Promise<void>,
  ) => void | Promise<void>;

  const test: TestFn;

  export default test;
}
