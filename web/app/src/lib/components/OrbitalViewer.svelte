<script lang="ts">
  import { ORBITALS, orbitalMesh, rotateOrbitalPoint, type OrbitalShape } from "../orbitalShapes";
  import { t } from "../i18n.svelte";

  let shape = $state<OrbitalShape>("p𝓏");
  let yaw = $state(35);
  let pitch = $state(-25);
  let canvas: HTMLCanvasElement | undefined = $state();
  let pointer: { id: number; x: number; y: number } | null = null;
  const mesh = $derived(orbitalMesh(shape));
  const size = 440;
  const middle = size / 2;
  const scale = 150;
  $effect(() => {
    const ctx = canvas?.getContext("2d");
    if (!ctx || !canvas) return;
    const palette = getComputedStyle(canvas);
    const ink = palette.color;
    const positive = palette.getPropertyValue("--orbital-positive").trim();
    const negative = palette.getPropertyValue("--orbital-negative").trim();
    const wire = palette.getPropertyValue("--shadow-strong").trim();
    const rotate = (point: Parameters<typeof rotateOrbitalPoint>[0]) =>
      rotateOrbitalPoint(point, yaw * Math.PI / 180, pitch * Math.PI / 180);
    const faces = mesh.map((face) => {
      const points = face.points.map(rotate);
      const depth = points.reduce((sum, point) => sum + point[2], 0) / points.length;
      return { points, depth, positive: face.positive };
    }).sort((a, b) => a.depth - b.depth);

    ctx.clearRect(0, 0, size, size);
    for (const face of faces) {
      ctx.beginPath();
      for (const [i, [x, y]] of face.points.entries()) {
        const px = middle + scale * x;
        const py = middle - scale * y;
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.closePath();
      ctx.fillStyle = face.positive ? positive : negative;
      ctx.fill();
      ctx.lineWidth = 0.65;
      ctx.strokeStyle = wire;
      ctx.stroke();
    }

    const axes = [
      { name: "x", point: [1, 0, 0] },
      { name: "y", point: [0, 1, 0] },
      { name: "z", point: [0, 0, 1] },
    ] as const;
    const origin = size - 54;
    ctx.strokeStyle = ink;
    ctx.fillStyle = ink;
    ctx.font = "16px system-ui";
    ctx.lineWidth = 1.5;
    for (const { name, point } of axes) {
      const [x, y] = rotate(point);
      const endX = origin + 28 * x;
      const endY = origin - 28 * y;
      ctx.beginPath();
      ctx.moveTo(origin, origin);
      ctx.lineTo(endX, endY);
      ctx.stroke();
      ctx.fillText(name, origin + 36 * x - 4, origin - 36 * y + 4);
    }
  });

  function beginDrag(event: PointerEvent) {
    if (!event.isPrimary || event.button !== 0 || !canvas) return;
    pointer = { id: event.pointerId, x: event.clientX, y: event.clientY };
    canvas.setPointerCapture(event.pointerId);
  }

  function drag(event: PointerEvent) {
    if (pointer?.id !== event.pointerId) return;
    const horizontal = yaw + event.clientX - pointer.x;
    yaw = ((horizontal + 180) % 360 + 360) % 360 - 180;
    pitch = Math.max(-90, Math.min(90, pitch + (event.clientY - pointer.y)));
    pointer = { id: event.pointerId, x: event.clientX, y: event.clientY };
  }
</script>

<div class="orbital">
  <div class="orbital-image" role="img" aria-label={t("Rotated angular shape of the {shape} orbital", { shape })}>
    <canvas
      bind:this={canvas}
      width={size}
      height={size}
      aria-hidden="true"
      onpointerdown={beginDrag}
      onpointermove={drag}
      onlostpointercapture={() => (pointer = null)}
    ></canvas>
  </div>
  <div class="controls">
    <label>
      {t("Orbital shape")}
      <select bind:value={shape}>
        {#each Object.keys(ORBITALS) as name (name)}
          <option value={name}>{name}</option>
        {/each}
      </select>
    </label>
    <label>{t("Horizontal rotation")} <input type="range" min="-180" max="180" bind:value={yaw} /></label>
    <label>{t("Vertical rotation")} <input type="range" min="-90" max="90" bind:value={pitch} /></label>
    <p>{t("Drag the shape or use the rotation sliders.")}</p>
    <div class="phases">
      <span><i class="positive"></i>{t("Positive phase")}</span>
      <span><i class="negative"></i>{t("Negative phase")}</span>
    </div>
    <p>{t("The surface shows angular shape and wavefunction phase. Radial nodes and orbital sizes are omitted.")}</p>
  </div>
</div>

<style>
  .orbital { display: grid; grid-template-columns: minmax(0, 15rem) minmax(0, 1fr); gap: 0.8rem; align-items: center; }
  .orbital-image { width: 100%; max-width: 15rem; justify-self: center; }
  canvas { display: block; width: 100%; touch-action: none; cursor: grab; }
  canvas:active { cursor: grabbing; }
  .controls { display: grid; gap: 0.45rem; font-size: 0.8rem; }
  label { display: grid; gap: 0.2rem; }
  select { width: fit-content; min-height: 36px; color: var(--ink); background: var(--panel-raised); }
  p { margin: 0; color: var(--dim); }
  .phases, .phases span { display: flex; flex-wrap: wrap; align-items: center; gap: 0.45rem; }
  .phases i { border-radius: 50%; width: 0.65rem; height: 0.65rem; }
  .phases .positive { background: var(--orbital-positive); }
  .phases .negative { background: var(--orbital-negative); }
  @media (max-width: 560px) { .orbital { grid-template-columns: 1fr; } }
</style>
