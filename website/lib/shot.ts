import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export type ShotTheme = 'light' | 'dark';

export interface ShotImage {
  src: string;
  width: number;
  height: number;
}

/** Shots are taken at twice the size they show at. */
const SCALE = 2;

/** Reads the size from the header of the PNG, so the page keeps its layout while the picture loads. */
export function readShot(name: string, theme: ShotTheme): ShotImage {
  const file = `${name}-${theme}.png`;
  const header = readFileSync(join(process.cwd(), 'public/images/shots', file)).subarray(0, 24);
  if (header.toString('latin1', 12, 16) !== 'IHDR') throw new Error(`Not a PNG: ${file}`);
  return {
    src: `/images/shots/${file}`,
    width: Math.round(header.readUInt32BE(16) / SCALE),
    height: Math.round(header.readUInt32BE(20) / SCALE),
  };
}
