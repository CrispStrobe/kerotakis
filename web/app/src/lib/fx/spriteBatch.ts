/** Instance data for the sprite pass, in the order the shader reads it. */

export const SPRITE_FLOATS = 12;
export const MAX_SPRITES = 2048;

export const SPRITE = {
  gasBubble: 0,
  grain: 1,
  droplet: 2,
  shard: 3,
  vapour: 4,
  ring: 5,
  shock: 6,
  flame: 7,
} as const;

export type SpriteKind = (typeof SPRITE)[keyof typeof SPRITE];

export class SpriteBatch {
  readonly data = new Float32Array(MAX_SPRITES * SPRITE_FLOATS);
  count = 0;
  /** Bounds of everything pushed, viewBox units. */
  minX = Infinity;
  minY = Infinity;
  maxX = -Infinity;
  maxY = -Infinity;

  clear(): void {
    this.count = 0;
    this.minX = this.minY = Infinity;
    this.maxX = this.maxY = -Infinity;
  }

  push(
    kind: SpriteKind,
    x: number, y: number, size: number, rotation: number,
    colour: readonly [number, number, number], alpha: number,
    seed: number, life: number, aspect = 1,
  ): void {
    if (this.count >= MAX_SPRITES || !(size > 0) || !(alpha > 0)) return;
    this.data.set(
      [x, y, size, rotation, colour[0], colour[1], colour[2], alpha, kind, seed, life, aspect],
      this.count * SPRITE_FLOATS,
    );
    this.count += 1;
    const reach = size * Math.max(1, aspect);
    this.minX = Math.min(this.minX, x - reach);
    this.maxX = Math.max(this.maxX, x + reach);
    this.minY = Math.min(this.minY, y - reach);
    this.maxY = Math.max(this.maxY, y + reach);
  }
}
