/** A 4x4 Bayer matrix: the order in which the pixels of a tile light up. */
const ORDER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

export const isLit = (x: number, y: number, level: number) => level * 16 > ORDER[(y & 3) * 4 + (x & 3)]! + 0.5;
