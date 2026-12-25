type Vector = readonly [number, number, number];
type AngularPart = (x: number, y: number, z: number) => number;

// Real spherical harmonics, up to scale and global phase, evaluated on
// the unit sphere. These are angular shapes, without radial factors.
export const ORBITALS = {
  s: () => 1,
  "pₓ": (x) => x,
  "pᵧ": (_, y) => y,
  "p𝓏": (_, __, z) => z,
  "dₓᵧ": (x, y) => 2 * x * y,
  "dₓ𝓏": (x, _, z) => 2 * x * z,
  "dᵧ𝓏": (_, y, z) => 2 * y * z,
  "d(x²−y²)": (x, y) => x * x - y * y,
  "d(z²)": (_, __, z) => (3 * z * z - 1) / 2,
  "f(z³)": (_, __, z) => (5 * z * z - 3) * z / 2,
  "f[x(5z²−1)]": (x, _, z) => 3 * Math.sqrt(15) / 16 * x * (5 * z * z - 1),
  "f[y(5z²−1)]": (_, y, z) => 3 * Math.sqrt(15) / 16 * y * (5 * z * z - 1),
  "f[z(x²−y²)]": (x, y, z) => 3 * Math.sqrt(3) / 2 * z * (x * x - y * y),
  "f(xyz)": (x, y, z) => 3 * Math.sqrt(3) * x * y * z,
  "f[x(x²−3y²)]": (x, y) => x * (x * x - 3 * y * y),
  "f[y(3x²−y²)]": (x, y) => y * (3 * x * x - y * y),
} satisfies Record<string, AngularPart>;

export type OrbitalShape = keyof typeof ORBITALS;

interface Face {
  points: readonly Vector[];
  positive: boolean;
}

export function orbitalMesh(shape: OrbitalShape): Face[] {
  const part: AngularPart = ORBITALS[shape];
  const polar = 24;
  const azimuth = 48;
  const sphere = (i: number, j: number): Vector => {
    const theta = Math.PI * i / polar;
    const phi = 2 * Math.PI * j / azimuth;
    return [
      Math.sin(theta) * Math.cos(phi),
      Math.sin(theta) * Math.sin(phi),
      Math.cos(theta),
    ];
  };
  const points = Array.from({ length: polar + 1 }, (_, i) =>
    Array.from({ length: azimuth + 1 }, (_, j): Vector => {
      const direction = sphere(i, j);
      const radius = Math.abs(part(...direction));
      return [direction[0] * radius, direction[1] * radius, direction[2] * radius];
    }),
  );
  return Array.from({ length: polar }, (_, i) =>
    Array.from({ length: azimuth }, (_, j): Face => ({
      points: [points[i]![j]!, points[i + 1]![j]!, points[i + 1]![j + 1]!, points[i]![j + 1]!],
      positive: part(...sphere(i + 0.5, j + 0.5)) >= 0,
    })),
  ).flat();
}

export function rotateOrbitalPoint([x, y, z]: Vector, yaw: number, pitch: number): Vector {
  const horizontal = x * Math.cos(yaw) + z * Math.sin(yaw);
  const depth = z * Math.cos(yaw) - x * Math.sin(yaw);
  return [
    horizontal,
    y * Math.cos(pitch) - depth * Math.sin(pitch),
    y * Math.sin(pitch) + depth * Math.cos(pitch),
  ];
}
