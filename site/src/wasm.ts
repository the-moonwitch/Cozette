// The page's side of crates/cozette-wasm.

interface Exports {
  memory: WebAssembly.Memory;
  alloc(length: number): number;
  dealloc(at: number, length: number): void;
}

type Function =
  | "contents"
  | "load"
  | "build"
  | "file_name"
  | "command"
  | "draw"
  | "read"
  | "last_panic";

/** Length and success, in front of every answer. */
const HEADER = 8;

export class Wasm {
  private constructor(private exports: Exports & Record<Function, (at: number, length: number) => number>) {}

  static async start(module: WebAssembly.Module): Promise<Wasm> {
    const { exports } = await WebAssembly.instantiate(module);
    return new Wasm(exports as never);
  }

  text(name: Function, request: string | Uint8Array): string {
    return new TextDecoder().decode(this.call(name, request));
  }

  /**
   * Throws an `Error` for people when the request was wrong. A `WebAssembly.RuntimeError` is a bug
   * on our side, and leaves the module in no state to go on.
   */
  call(name: Function, request: string | Uint8Array): Uint8Array<ArrayBuffer> {
    const bytes = typeof request === "string" ? new TextEncoder().encode(request) : request;
    const at = this.exports.alloc(bytes.length) >>> 0;
    new Uint8Array(this.exports.memory.buffer, at, bytes.length).set(bytes);
    let answer: number;
    try {
      answer = this.exports[name](at, bytes.length) >>> 0;
    } catch (error) {
      if (name === "last_panic") throw error;
      const panic = this.text("last_panic", "");
      throw new WebAssembly.RuntimeError(`cozette broke, which is a bug: ${panic || error}`);
    }
    const header = new DataView(this.exports.memory.buffer, answer, HEADER);
    const length = header.getUint32(0, true);
    const ok = header.getUint32(4, true) === 1;
    const body = new Uint8Array(this.exports.memory.buffer, answer + HEADER, length).slice();
    this.exports.dealloc(answer, HEADER + length);
    if (!ok) throw new Error(new TextDecoder().decode(body));
    return body;
  }
}
