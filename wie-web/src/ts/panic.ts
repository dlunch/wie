export let rustPanic: Error | undefined;

export function isWasmTrap(error: unknown): boolean {
  return error instanceof WebAssembly.RuntimeError || error instanceof RangeError
    || (error instanceof Error && error.name === "InternalError" && error.message === "too much recursion");
}

export function recordPanic(message: string): void {
  rustPanic = new Error(message);
  rustPanic.name = "RustPanic";
}
