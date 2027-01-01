const CRC = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let bit = 0; bit < 8; bit++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});

function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = CRC[(crc ^ byte) & 0xff]! ^ (crc >>> 8);
  return ~crc >>> 0;
}

const u16 = (...values: number[]) => values.flatMap((n) => [n & 0xff, (n >>> 8) & 0xff]);
const u32 = (...values: number[]) => values.flatMap((n) => u16(n & 0xffff, n >>> 16));

/** A zip of files, stored without compression. */
export function zip(files: { path: string; content: string | Uint8Array }[]): Uint8Array<ArrayBuffer> {
  const encoder = new TextEncoder();
  const version = 20;
  const utf8Names = 1 << 11;
  const stored = 0;
  // Midnight on the first of january 1980, the earliest date a zip can hold.
  const [time, date] = [0, 0x21];
  const chunks: Uint8Array[] = [];
  let size = 0;
  const add = (chunk: Uint8Array) => {
    chunks.push(chunk);
    size += chunk.length;
  };
  const directory: number[] = [];
  for (const { path, content } of files) {
    const name = encoder.encode(path);
    const bytes = typeof content === "string" ? encoder.encode(content) : content;
    const shared = [
      ...u16(version, utf8Names, stored, time, date),
      ...u32(crc32(bytes), bytes.length, bytes.length),
      ...u16(name.length, 0),
    ];
    const offset = size;
    add(Uint8Array.from([...u32(0x04034b50), ...shared, ...name]));
    add(bytes);
    directory.push(
      ...u32(0x02014b50), ...u16(version), ...shared, ...u16(0, 0, 0), ...u32(0, offset), ...name,
    );
  }
  add(Uint8Array.from([
    ...directory,
    ...u32(0x06054b50), ...u16(0, 0, files.length, files.length),
    ...u32(directory.length, size), ...u16(0),
  ]));
  const out = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    out.set(chunk, at);
    at += chunk.length;
  }
  return out;
}
