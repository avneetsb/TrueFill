import { useMemo } from "react";

/**
 * Pure-TypeScript ISO/IEC 18004 QR Code SVG renderer (Byte mode, EC level L, Versions 1–10).
 * Zero external npm dependencies; renders crisp dark-on-white scannable `otpauth://` codes.
 */

// Version 1..10 EC-level-L specs: [totalDataCodewords, ecCodewordsPerBlock, group1Blocks, group1Data, group2Blocks, group2Data]
const VERSION_SPECS_L: ReadonlyArray<[number, number, number, number, number, number]> = [
  [0, 0, 0, 0, 0, 0], // placeholder index 0
  [19, 7, 1, 19, 0, 0],
  [34, 10, 1, 34, 0, 0],
  [55, 15, 1, 55, 0, 0],
  [80, 20, 1, 80, 0, 0],
  [108, 26, 1, 108, 0, 0],
  [136, 18, 2, 68, 0, 0],
  [156, 20, 2, 78, 0, 0],
  [194, 24, 2, 97, 0, 0],
  [232, 30, 2, 116, 0, 0],
  [274, 18, 2, 68, 2, 69],
];

// Alignment pattern center coordinates per version (ISO/IEC 18004 Table E.1)
const ALIGN_CENTERS: ReadonlyArray<ReadonlyArray<number>> = [
  [],
  [],
  [6, 18],
  [6, 22],
  [6, 26],
  [6, 30],
  [6, 34],
  [6, 22, 38],
  [6, 24, 42],
  [6, 26, 46],
  [6, 28, 50],
];

// GF(256) log/exp tables with primitive polynomial 0x11d
const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(() => {
  let x = 1;
  for (let i = 0; i < 255; i += 1) {
    GF_EXP[i] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i += 1) {
    GF_EXP[i] = GF_EXP[i - 255];
  }
})();

function gfMul(a: number, b: number): number {
  if (a === 0 || b === 0) return 0;
  return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function rsGeneratorPoly(degree: number): Uint8Array {
  let poly = new Uint8Array([1]);
  for (let i = 0; i < degree; i += 1) {
    const next = new Uint8Array(poly.length + 1);
    const root = GF_EXP[i];
    for (let j = 0; j < poly.length; j += 1) {
      next[j] ^= poly[j];
      next[j + 1] ^= gfMul(poly[j], root);
    }
    poly = next;
  }
  return poly;
}

function rsComputeEc(data: Uint8Array, ecCount: number): Uint8Array {
  const gen = rsGeneratorPoly(ecCount);
  const rem = new Uint8Array(ecCount);
  for (let i = 0; i < data.length; i += 1) {
    const factor = data[i] ^ rem[0];
    rem.copyWithin(0, 1);
    rem[ecCount - 1] = 0;
    for (let j = 0; j < ecCount; j += 1) {
      rem[j] ^= gfMul(gen[j + 1], factor);
    }
  }
  return rem;
}

function pickVersion(byteLen: number): number {
  for (let v = 1; v <= 10; v += 1) {
    const countBits = v <= 9 ? 8 : 16;
    const totalBits = 4 + countBits + byteLen * 8;
    const capBytes = VERSION_SPECS_L[v][0];
    if (Math.ceil(totalBits / 8) <= capBytes) {
      return v;
    }
  }
  return 10;
}

function encodeCodewords(bytes: Uint8Array, version: number): Uint8Array {
  const [totalData, ecPerBlock, g1Blocks, g1Data, g2Blocks, g2Data] = VERSION_SPECS_L[version];
  const bits: number[] = [];
  const pushBits = (val: number, len: number) => {
    for (let i = len - 1; i >= 0; i -= 1) {
      bits.push((val >> i) & 1);
    }
  };

  // Mode indicator 0100 (Byte mode)
  pushBits(0b0100, 4);
  const countBits = version <= 9 ? 8 : 16;
  const maxBytes = totalData - Math.ceil((4 + countBits) / 8);
  const payload = bytes.length > maxBytes ? bytes.slice(0, maxBytes) : bytes;
  pushBits(payload.length, countBits);
  for (let i = 0; i < payload.length; i += 1) {
    pushBits(payload[i], 8);
  }

  // Terminator (up to 4 zero bits)
  const capBits = totalData * 8;
  const terminator = Math.min(4, capBits - bits.length);
  for (let i = 0; i < terminator; i += 1) bits.push(0);
  while (bits.length % 8 !== 0) bits.push(0);

  const dataBytes = new Uint8Array(totalData);
  const byteCount = Math.min(totalData, bits.length / 8);
  for (let i = 0; i < byteCount; i += 1) {
    let b = 0;
    for (let j = 0; j < 8; j += 1) {
      b = (b << 1) | bits[i * 8 + j];
    }
    dataBytes[i] = b;
  }
  // Pad bytes alternating 0xEC, 0x11
  for (let i = byteCount; i < totalData; i += 1) {
    dataBytes[i] = (i - byteCount) % 2 === 0 ? 0xec : 0x11;
  }

  // Split into RS blocks
  const dataBlocks: Uint8Array[] = [];
  const ecBlocks: Uint8Array[] = [];
  let offset = 0;
  for (let i = 0; i < g1Blocks; i += 1) {
    const blk = dataBytes.slice(offset, offset + g1Data);
    offset += g1Data;
    dataBlocks.push(blk);
    ecBlocks.push(rsComputeEc(blk, ecPerBlock));
  }
  for (let i = 0; i < g2Blocks; i += 1) {
    const blk = dataBytes.slice(offset, offset + g2Data);
    offset += g2Data;
    dataBlocks.push(blk);
    ecBlocks.push(rsComputeEc(blk, ecPerBlock));
  }

  // Interleave data codewords, then EC codewords
  const out: number[] = [];
  const maxDataLen = Math.max(g1Data, g2Data);
  for (let i = 0; i < maxDataLen; i += 1) {
    for (const blk of dataBlocks) {
      if (i < blk.length) out.push(blk[i]);
    }
  }
  for (let i = 0; i < ecPerBlock; i += 1) {
    for (const blk of ecBlocks) {
      out.push(blk[i]);
    }
  }
  return Uint8Array.from(out);
}

function computeFormatBits(mask: number): number {
  // EC Level L = 01
  const data = (0b01 << 3) | mask;
  let rem = data << 10;
  const gen = 0x537;
  for (let i = 14; i >= 10; i -= 1) {
    if ((rem >> i) & 1) {
      rem ^= gen << (i - 10);
    }
  }
  return ((data << 10) | rem) ^ 0x5412;
}

function computeVersionBits(version: number): number {
  let rem = version << 12;
  const gen = 0x1f25;
  for (let i = 17; i >= 12; i -= 1) {
    if ((rem >> i) & 1) {
      rem ^= gen << (i - 12);
    }
  }
  return (version << 12) | rem;
}

export function buildQrMatrix(text: string): boolean[][] {
  const bytes = new TextEncoder().encode(text);
  const version = pickVersion(bytes.length);
  const size = 17 + version * 4;
  const modules: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false));
  const reserved: boolean[][] = Array.from({ length: size }, () => Array(size).fill(false));

  const setFunc = (r: number, c: number, dark: boolean) => {
    if (r >= 0 && r < size && c >= 0 && c < size) {
      modules[r][c] = dark;
      reserved[r][c] = true;
    }
  };

  // Finder patterns + separators
  const drawFinder = (top: number, left: number) => {
    for (let dr = -1; dr <= 7; dr += 1) {
      for (let dc = -1; dc <= 7; dc += 1) {
        const r = top + dr;
        const c = left + dc;
        if (r < 0 || r >= size || c < 0 || c >= size) continue;
        const inBorder = dr === 0 || dr === 6 || dc === 0 || dc === 6;
        const inCenter = dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4;
        const isDark = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6 && (inBorder || inCenter);
        setFunc(r, c, isDark);
      }
    }
  };
  drawFinder(0, 0);
  drawFinder(0, size - 7);
  drawFinder(size - 7, 0);

  // Alignment patterns
  const centers = ALIGN_CENTERS[version];
  for (const cr of centers) {
    for (const cc of centers) {
      if (
        (cr <= 8 && cc <= 8) ||
        (cr <= 8 && cc >= size - 8) ||
        (cr >= size - 8 && cc <= 8)
      ) {
        continue;
      }
      for (let dr = -2; dr <= 2; dr += 1) {
        for (let dc = -2; dc <= 2; dc += 1) {
          const isDark = Math.max(Math.abs(dr), Math.abs(dc)) !== 1;
          setFunc(cr + dr, cc + dc, isDark);
        }
      }
    }
  }

  // Timing patterns
  for (let i = 8; i < size - 8; i += 1) {
    const dark = i % 2 === 0;
    if (!reserved[6][i]) setFunc(6, i, dark);
    if (!reserved[i][6]) setFunc(i, 6, dark);
  }

  // Dark module
  setFunc(size - 8, 8, true);

  // Reserve format info strips
  for (let i = 0; i <= 8; i += 1) {
    if (!reserved[8][i]) setFunc(8, i, false);
    if (!reserved[i][8]) setFunc(i, 8, false);
  }
  for (let i = 0; i < 8; i += 1) {
    if (!reserved[8][size - 1 - i]) setFunc(8, size - 1 - i, false);
    if (!reserved[size - 1 - i][8]) setFunc(size - 1 - i, 8, false);
  }

  // Version info (v >= 7)
  if (version >= 7) {
    const vBits = computeVersionBits(version);
    for (let i = 0; i < 18; i += 1) {
      const dark = ((vBits >> i) & 1) === 1;
      const a = Math.floor(i / 3);
      const b = (i % 3) + size - 11;
      setFunc(a, b, dark);
      setFunc(b, a, dark);
    }
  }

  // Place data bits in zig-zag order
  const codewords = encodeCodewords(bytes, version);
  let bitIdx = 0;
  const totalBits = codewords.length * 8;
  let upward = true;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let vert = 0; vert < size; vert += 1) {
      const r = upward ? size - 1 - vert : vert;
      for (let j = 0; j < 2; j += 1) {
        const c = right - j;
        if (!reserved[r][c]) {
          let dark = false;
          if (bitIdx < totalBits) {
            dark = ((codewords[bitIdx >> 3] >> (7 - (bitIdx & 7))) & 1) === 1;
            bitIdx += 1;
          }
          // Mask 0: (r + c) % 2 === 0
          if ((r + c) % 2 === 0) dark = !dark;
          modules[r][c] = dark;
        }
      }
    }
    upward = !upward;
  }

  // Write format info for mask 0
  const fmt = computeFormatBits(0);
  for (let i = 0; i < 15; i += 1) {
    const dark = ((fmt >> i) & 1) === 1;
    // Vertical copy (top-left + bottom-left)
    if (i < 6) modules[i][8] = dark;
    else if (i < 8) modules[i + 1][8] = dark;
    else modules[size - 15 + i][8] = dark;
    // Horizontal copy (top-left + top-right)
    if (i < 8) modules[8][size - 1 - i] = dark;
    else if (i < 9) modules[8][15 - i] = dark;
    else modules[8][14 - i] = dark;
  }

  return modules;
}

export interface QrCodeSvgProps {
  value: string;
  size?: number;
  label?: string;
}

export function QrCodeSvg({
  value,
  size = 180,
  label = "Authenticator setup QR code",
}: QrCodeSvgProps) {
  const matrix = useMemo(() => buildQrMatrix(value), [value]);
  const quiet = 4;
  const dim = matrix.length + quiet * 2;

  const pathData = useMemo(() => {
    let d = "";
    for (let r = 0; r < matrix.length; r += 1) {
      for (let c = 0; c < matrix[r].length; c += 1) {
        if (matrix[r][c]) {
          d += `M${c + quiet},${r + quiet}h1v1h-1z`;
        }
      }
    }
    return d;
  }, [matrix]);

  return (
    <svg
      role="img"
      aria-label={label}
      data-testid="qr-code-svg"
      width={size}
      height={size}
      viewBox={`0 0 ${dim} ${dim}`}
      shapeRendering="crispEdges"
      className="rounded-lg border border-[#323846] bg-white p-1"
    >
      <rect width={dim} height={dim} fill="#ffffff" />
      <path d={pathData} fill="#090c11" />
    </svg>
  );
}
