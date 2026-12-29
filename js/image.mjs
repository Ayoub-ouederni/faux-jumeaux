// The `.fj` file format: see crates/machine/src/image.rs, which is what the contract enforces.

const MAGIC = 'FJ01';
const HEADER = 16;

/** Reads the header of a `.fj` file. Throws a readable error if it is not one. */
export function readImage(file) {
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength);
  if (file.length < HEADER || String.fromCharCode(...file.subarray(0, 4)) !== MAGIC) {
    throw new Error('not a .fj program');
  }
  const [codeLength, dataAddress, dataLength] = [4, 8, 12].map((at) => view.getUint32(at, true));
  if (file.length !== HEADER + codeLength + dataLength) throw new Error('truncated .fj program');
  return { codeLength, dataAddress, dataLength };
}

/** Turns a RISC-V ELF, linked with programs/runtime/link.ld, into a `.fj` file. */
export function packElf(elf) {
  const view = new DataView(elf.buffer, elf.byteOffset, elf.byteLength);
  const u16 = (at) => view.getUint16(at, true);
  const u32 = (at) => view.getUint32(at, true);
  if (u32(0) !== 0x464c457f || elf[4] !== 1 || u16(18) !== 243) throw new Error('not a 32-bit RISC-V ELF');

  const symbols = readSymbols(elf, u32, u16);
  const [codeEnd, dataStart, dataEnd] = ['__code_end', '__data_start', '__data_end'].map((name) => {
    if (!symbols.has(name)) throw new Error(`${name} is missing: link with programs/runtime/link.ld`);
    return symbols.get(name);
  });

  const memory = new Uint8Array(dataEnd);
  const [segments, segmentSize, segmentCount] = [u32(28), u16(42), u16(44)];
  for (let i = 0; i < segmentCount; i++) {
    const at = segments + i * segmentSize;
    const [type, offset, address, size] = [u32(at), u32(at + 4), u32(at + 8), u32(at + 16)];
    const LOAD = 1;
    if (type === LOAD && address < dataEnd) {
      memory.set(elf.subarray(offset, offset + Math.min(size, dataEnd - address)), address);
    }
  }

  const file = new Uint8Array(HEADER + codeEnd + dataEnd - dataStart);
  const header = new DataView(file.buffer);
  file.set([...MAGIC].map((c) => c.charCodeAt(0)));
  [codeEnd, dataStart, dataEnd - dataStart].forEach((value, i) => header.setUint32(4 + 4 * i, value, true));
  file.set(memory.subarray(0, codeEnd), HEADER);
  file.set(memory.subarray(dataStart), HEADER + codeEnd);
  return file;
}

function readSymbols(elf, u32, u16) {
  const [sections, sectionSize, sectionCount] = [u32(32), u16(46), u16(48)];
  const section = (i) => sections + i * sectionSize;
  const symbols = new Map();
  for (let i = 0; i < sectionCount; i++) {
    const SYMBOL_TABLE = 2;
    if (u32(section(i) + 4) !== SYMBOL_TABLE) continue;
    const names = u32(section(u32(section(i) + 24)) + 16);
    const [start, size] = [u32(section(i) + 16), u32(section(i) + 20)];
    for (let at = start; at < start + size; at += 16) {
      let end = names + u32(at);
      const begin = end;
      while (elf[end]) end++;
      symbols.set(String.fromCharCode(...elf.subarray(begin, end)), u32(at + 4));
    }
  }
  return symbols;
}
