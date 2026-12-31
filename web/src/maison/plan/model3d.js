// The drawn floor as a cut model (« Épuré »): plain floors that take the
// colour of what they say, low walls with a dark cut, windows. One scene for
// both views: « Dessus » is the same camera brought above with a long lens,
// so that going from the plan to the 3D is a movement, not another drawing.
// Drawn on demand; the names over it are the page's (HTML), placed through
// `project`. Loaded only when shown (three.js is a separate chunk).

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { bbox, inside } from './geometry.js';
import { isOutdoor, shownRooms } from './vivant.js';

const M = 0.01; // cm → m
const HEIGHT = 150;
const SILL = 60;
const CUT = 4;
const MOVE_MS = 750;

/** The two points of view: how far from the vertical, which way, what lens. */
const VIEWS = {
  top: { polar: 0.0001, azimuth: 0, fov: 8 },
  '3d': { polar: 0.72, azimuth: 0.26, fov: 26 },
};

function slab(x, y, w, h, z0, z1) {
  const geo = new THREE.BoxGeometry(Math.max(w, 1) * M, Math.max(z1 - z0, 0.5) * M, Math.max(h, 1) * M);
  geo.translate((x + w / 2) * M, ((z0 + z1) / 2) * M, (y + h / 2) * M);
  return geo;
}

/** A wall's box turned by its `r` degrees around its centre. */
function turned(w, z0, z1) {
  const geo = slab(-w.w / 2, -w.h / 2, w.w, w.h, z0, z1);
  geo.rotateY((-(w.r ?? 0) * Math.PI) / 180);
  geo.translate((w.x + w.w / 2) * M, 0, (w.y + w.h / 2) * M);
  return geo;
}

function hatch(line, ground) {
  const c = document.createElement('canvas');
  c.width = c.height = 64;
  const g = c.getContext('2d');
  g.fillStyle = ground;
  g.fillRect(0, 0, 64, 64);
  g.strokeStyle = line;
  g.lineWidth = 5;
  for (let x = -64; x <= 128; x += 32) {
    g.beginPath();
    g.moveTo(x, 64);
    g.lineTo(x + 64, 0);
    g.stroke();
  }
  const map = new THREE.CanvasTexture(c);
  map.wrapS = map.wrapT = THREE.RepeatWrapping;
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = 4;
  // The floors' UVs are metres: a stripe every 20 cm.
  map.repeat.set(2.5, 2.5);
  return map;
}

export function mount(host, { floor, view = '3d', onroom = () => {}, onframe = () => {} }) {
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, powerPreference: 'low-power' });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setClearColor(0x000000, 0);
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.shadowMap.autoUpdate = false;
  const canvas = renderer.domElement;
  canvas.style.display = 'block';
  canvas.style.touchAction = 'none';
  host.appendChild(canvas);

  const scene = new THREE.Scene();
  const hemi = new THREE.HemisphereLight(0xffffff, 0xffffff, 1.9);
  const sun = new THREE.DirectionalLight(0xffffff, 1.5);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  sun.shadow.radius = 6;
  sun.shadow.normalBias = 0.04;
  scene.add(hemi, sun, sun.target);

  const camera = new THREE.PerspectiveCamera(VIEWS[view].fov, 1, 0.5, 1200);
  const controls = new OrbitControls(camera, canvas);
  controls.enableDamping = true;
  controls.dampingFactor = 0.12;
  controls.maxPolarAngle = Math.PI * 0.42;

  // ---- the house (its shape never changes, only its colours) ------------------------

  const rooms = shownRooms(floor);
  const floors = new Map(); // room id → { mesh, plain, hatched }
  for (const r of rooms) {
    const geo = new THREE.ShapeGeometry(new THREE.Shape(r.poly.map(([x, y]) => new THREE.Vector2(x * M, y * M))));
    geo.rotateX(Math.PI / 2);
    const plain = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide, transparent: true });
    const mesh = new THREE.Mesh(geo, plain);
    mesh.position.y = isOutdoor(r) ? -0.02 : 0;
    const hatched = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });
    scene.add(mesh);
    floors.set(r.id, { mesh, plain, hatched });
  }

  const sideMat = new THREE.MeshLambertMaterial();
  const cutMat = new THREE.MeshBasicMaterial();
  const lineMat = new THREE.LineBasicMaterial();
  const sides = [];
  const cuts = [];
  for (const w of floor.walls ?? []) {
    const top = Math.min(w.height ?? HEIGHT, HEIGHT);
    sides.push(turned(w, 0, top - CUT));
    cuts.push(turned(w, top - CUT, top));
  }
  // Under a window, the wall goes on.
  for (const o of floor.openings ?? []) if (o.kind === 'window') sides.push(slab(o.x, o.y, o.w, o.h, 0, SILL));
  const solid = (geos, material, shadow) => {
    if (!geos.length) return;
    const mesh = new THREE.Mesh(mergeGeometries(geos), material);
    mesh.castShadow = shadow;
    scene.add(mesh);
  };
  if (sides.length) {
    const edges = sides.map((g) => new THREE.EdgesGeometry(g));
    scene.add(new THREE.LineSegments(mergeGeometries(edges), lineMat));
    edges.forEach((g) => g.dispose());
  }
  solid(sides, sideMat, true);
  solid(cuts, cutMat, false);
  [...sides, ...cuts].forEach((g) => g.dispose());

  // What fills each opening: its glass or its door, and a shutter as low as it is.
  const openings = (floor.openings ?? []).map((o) => {
    if (o.kind === 'door') {
      // An inner door says nothing; one with a sensor gets a sill that can.
      const mat = new THREE.MeshBasicMaterial();
      const mesh = new THREE.Mesh(slab(o.x, o.y, o.w, o.h, 0, 3), mat);
      scene.add(mesh);
      return { o, mesh, mat, shutter: null, shutterMat: null };
    }
    const low = o.kind === 'window' ? SILL : 0;
    const across = o.w >= o.h;
    const thick = (across ? o.h : o.w) * (o.kind === 'gate' ? 0.5 : 0.35);
    const inset = ((across ? o.h : o.w) - thick) / 2;
    const thin = across ? [o.x, o.y + inset, o.w, thick] : [o.x + inset, o.y, thick, o.h];
    const mat = new THREE.MeshLambertMaterial({ transparent: o.kind !== 'gate', opacity: o.kind === 'gate' ? 1 : 0.82 });
    const mesh = new THREE.Mesh(slab(...thin, low, HEIGHT - 6), mat);
    scene.add(mesh);
    // Unit height, scaled down from the top as it closes.
    const shutterMat = new THREE.MeshLambertMaterial();
    const shutter = new THREE.Mesh(slab(o.x + (across ? 0 : 2), o.y + (across ? 2 : 0), o.w - (across ? 0 : 4), o.h - (across ? 4 : 0), -100, 0), shutterMat);
    shutter.position.y = HEIGHT * M;
    shutter.visible = false;
    scene.add(shutter);
    return { o, mesh, mat, shutter, shutterMat, tall: HEIGHT - low };
  });

  const [w, h] = floor.size;
  const shade = new THREE.Mesh(new THREE.PlaneGeometry(w * M * 3, h * M * 3), new THREE.ShadowMaterial({ opacity: 0.16 }));
  shade.rotation.x = -Math.PI / 2;
  shade.position.set((w / 2) * M, -0.04, (h / 2) * M);
  shade.receiveShadow = true;
  scene.add(shade);
  const span = Math.max(w, h) * M * 0.62;
  sun.target.position.set((w / 2) * M, 0, (h / 2) * M);
  sun.position.copy(sun.target.position).add(new THREE.Vector3(-9, 24, -12));
  Object.assign(sun.shadow.camera, { left: -span, right: span, top: span, bottom: -span, near: 1, far: 80 });
  sun.shadow.camera.updateProjectionMatrix();

  // The room looked at: its outline.
  const ringMat = new THREE.LineBasicMaterial();
  let ring = null;

  // ---- the camera --------------------------------------------------------------------

  const ray = new THREE.Raycaster();
  const ground = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  let current = view;
  let looked = null;
  let anim = null;
  let touched = false;
  let raf = 0;

  /** The points that must stay in the picture: the house's own corners, not
   *  those of a box around it (seen at an angle, it would look small). */
  function corners(roomId) {
    const r = roomId && rooms.find((x) => x.id === roomId);
    const at = (x, y, z) => new THREE.Vector3(x * M, z * M, y * M);
    if (r) {
      // A room is seen with what is around it.
      const b = bbox(r.poly);
      const more = Math.max(120, Math.max(b.w, b.h) * 0.45);
      const out = [];
      for (const x of [b.x - more, b.x + b.w + more]) for (const y of [b.y - more, b.y + b.h + more]) for (const z of [0, HEIGHT]) out.push(at(x, y, z));
      return out;
    }
    return [
      ...rooms.flatMap((x) => x.poly.map(([px, py]) => at(px, py, 0))),
      ...(floor.devices ?? []).map((s) => at(s.x, s.y, 0)),
      ...(floor.walls ?? []).flatMap((v) => [0, 1].flatMap((i) => [0, 1].map((j) => at(v.x + i * v.w, v.y + j * v.h, HEIGHT)))),
    ];
  }

  const probe = new THREE.PerspectiveCamera();
  function pose({ polar, azimuth, fov }, points) {
    const box = new THREE.Box3().setFromPoints(points);
    const target = box.getCenter(new THREE.Vector3());
    target.y = 0;
    const dir = new THREE.Vector3().setFromSphericalCoords(1, polar, azimuth);
    probe.fov = fov;
    probe.aspect = camera.aspect;
    probe.near = 0.5;
    probe.far = 1200;
    probe.updateProjectionMatrix();
    const p = new THREE.Vector3();
    const fits = (dist) => {
      probe.position.copy(target).addScaledVector(dir, dist);
      probe.lookAt(target);
      probe.updateMatrixWorld();
      return points.every((k) => {
        p.copy(k).project(probe);
        return Math.abs(p.x) <= 0.95 && Math.abs(p.y) <= 0.93 && p.z < 1;
      });
    };
    let far = 900;
    for (let round = 0; round < 4; round++) {
      let near = 1;
      far = 900;
      for (let i = 0; i < 24; i++) {
        const mid = (near + far) / 2;
        if (fits(mid)) far = mid;
        else near = mid;
      }
      // Then look at the middle of what is seen, and come closer.
      fits(far);
      const seen = new THREE.Box3().setFromPoints(points.map((k) => k.clone().project(probe)));
      const c = seen.getCenter(new THREE.Vector3());
      ray.setFromCamera(new THREE.Vector2(c.x, c.y), probe);
      if (round < 3) ray.ray.intersectPlane(ground, target);
    }
    return { target, polar, azimuth, fov, dist: far };
  }

  function apply(s) {
    camera.fov = s.fov;
    camera.updateProjectionMatrix();
    controls.target.copy(s.target);
    camera.position.copy(s.target).add(new THREE.Vector3().setFromSphericalCoords(s.dist, Math.max(0.0001, s.polar), s.azimuth));
    camera.lookAt(s.target);
    controls.minDistance = s.dist * 0.12;
    controls.maxDistance = s.dist * 2.2;
  }

  function now() {
    const v = new THREE.Spherical().setFromVector3(camera.position.clone().sub(controls.target));
    return { target: controls.target.clone(), polar: v.phi, azimuth: v.theta, fov: camera.fov, dist: v.radius };
  }

  /** Above, one moves the plan about; in 3D, one turns around it. */
  function gestures() {
    const top = current === 'top';
    controls.enableRotate = !top;
    controls.mouseButtons.LEFT = top ? THREE.MOUSE.PAN : THREE.MOUSE.ROTATE;
    controls.touches.ONE = top ? THREE.TOUCH.PAN : THREE.TOUCH.ROTATE;
  }

  const still = () => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

  function go(moving = true) {
    const base = VIEWS[current];
    const to = pose(base, corners(looked));
    touched = false;
    if (!moving || still()) {
      anim = null;
      controls.enabled = true;
      apply(to);
    } else {
      const from = now();
      // The short way round.
      from.azimuth -= Math.round((from.azimuth - to.azimuth) / (2 * Math.PI)) * 2 * Math.PI;
      anim = { from, to, start: performance.now() };
      controls.enabled = false;
    }
    wake();
  }

  function step(at) {
    const k = Math.min(1, (at - anim.start) / MOVE_MS);
    const e = k < 0.5 ? 4 * k ** 3 : 1 - (-2 * k + 2) ** 3 / 2;
    const { from, to } = anim;
    const mix = (a, b) => a + (b - a) * e;
    const fov = mix(from.fov, to.fov);
    // What is seen (distance × lens) moves evenly, not the distance alone:
    // the house does not shrink then grow on the way.
    const seen = (s) => s.dist * Math.tan((s.fov * Math.PI) / 360);
    apply({
      target: from.target.clone().lerp(to.target, e),
      polar: mix(from.polar, to.polar),
      azimuth: mix(from.azimuth, to.azimuth),
      fov,
      dist: mix(seen(from), seen(to)) / Math.tan((fov * Math.PI) / 360),
    });
    if (k >= 1) {
      apply(to);
      anim = null;
      controls.enabled = true;
    }
  }

  function loop(at) {
    raf = 0;
    if (anim) step(at);
    const moving = anim ? true : controls.update();
    renderer.render(scene, camera);
    onframe();
    if (moving && !raf) raf = requestAnimationFrame(loop);
  }
  function wake() {
    if (!raf) raf = requestAnimationFrame(loop);
  }
  controls.addEventListener('change', wake);
  controls.addEventListener('start', () => (touched = true));

  const resize = () => {
    const W = host.clientWidth || 1;
    const H = host.clientHeight || 1;
    renderer.setSize(W, H, false);
    canvas.style.width = `${W}px`;
    canvas.style.height = `${H}px`;
    camera.aspect = W / H;
    camera.updateProjectionMatrix();
    // Until someone moves it, the house fits its box.
    if (!touched) go(false);
    wake();
  };
  const observer = new ResizeObserver(resize);

  // ---- a tap on a room ----------------------------------------------------------------

  let downAt = null;
  const onDown = (e) => (downAt = { x: e.clientX, y: e.clientY, id: e.pointerId });
  const onUp = (e) => {
    if (!downAt || downAt.id !== e.pointerId || Math.hypot(e.clientX - downAt.x, e.clientY - downAt.y) > 6) return;
    const b = canvas.getBoundingClientRect();
    ray.setFromCamera(new THREE.Vector2(((e.clientX - b.left) / b.width) * 2 - 1, 1 - ((e.clientY - b.top) / b.height) * 2), camera);
    const p = ray.ray.intersectPlane(ground, new THREE.Vector3());
    const hit = p && rooms.filter((r) => inside(r.poly, p.x / M, p.z / M)).sort((a, z) => bbox(a.poly).w - bbox(z.poly).w)[0];
    onroom(hit?.id ?? null);
  };
  canvas.addEventListener('pointerdown', onDown);
  canvas.addEventListener('pointerup', onUp);

  gestures();
  observer.observe(host);
  resize();

  let textures = { key: '', none: null, stale: null };
  const v = new THREE.Vector3();

  return {
    /** Where a point of the plan (cm) is on screen (px), or null behind. */
    project(x, y, z = 0) {
      v.set(x * M, z * M, y * M).project(camera);
      if (v.z > 1) return null;
      return [((v.x + 1) / 2) * host.clientWidth, ((1 - v.y) / 2) * host.clientHeight];
    },
    /** The colours. `palette`: the skin's; `rooms`: id → { color } or
     *  { hatch: 'none' | 'stale' }; `openings`, in the plan's order:
     *  { open, closed } (`closed`: how far the shutter is down, 0 to 1). */
    paint({ palette, rooms: tints, openings: states }) {
      const key = [palette.hatch, palette.floor, palette.stale].join();
      if (textures.key !== key) {
        textures.none?.dispose();
        textures.stale?.dispose();
        textures = { key, none: hatch(palette.hatch, palette.floor), stale: hatch(palette.stale, palette.floor) };
      }
      sideMat.color.set(palette.side);
      cutMat.color.set(palette.cut);
      lineMat.color.set(palette.line);
      ringMat.color.set(palette.accent);
      shade.material.opacity = palette.shadow;
      for (const r of rooms) {
        const f = floors.get(r.id);
        const tint = tints.get(r.id) ?? {};
        if (tint.hatch) {
          f.hatched.map = textures[tint.hatch];
          f.hatched.needsUpdate = true;
          f.mesh.material = f.hatched;
        } else {
          f.plain.color.set(tint.color ?? (isOutdoor(r) ? palette.outside : palette.floor));
          f.plain.opacity = isOutdoor(r) ? palette.outsideOpacity * (r.kind === 'driveway' ? 0.55 : 1) : 1;
          f.mesh.material = f.plain;
        }
      }
      openings.forEach((it, i) => {
        const s = states[i] ?? {};
        const plain = it.o.kind === 'gate' ? palette.gate : it.o.kind === 'door' ? palette.floor : palette.glass;
        it.mat.color.set(s.open ? palette.open : plain);
        if (it.o.kind === 'door') it.mesh.visible = Boolean(s.open);
        if (!it.shutter) return;
        it.shutterMat.color.set(palette.shutter);
        it.shutter.visible = (s.closed ?? 0) > 0.02;
        it.shutter.scale.y = Math.max(0.02, ((s.closed ?? 0) * it.tall) / 100);
      });
      renderer.shadowMap.needsUpdate = true;
      wake();
    },
    look(next) {
      if (next === current) return;
      current = next;
      gestures();
      go();
    },
    /** A room in the middle, or the whole house (null). */
    focus(id) {
      looked = id;
      if (ring) {
        scene.remove(ring);
        ring.geometry.dispose();
        ring = null;
      }
      const r = id && rooms.find((x) => x.id === id);
      if (r) {
        ring = new THREE.LineLoop(new THREE.BufferGeometry().setFromPoints(r.poly.map(([x, y]) => new THREE.Vector3(x * M, 0.02, y * M))), ringMat);
        scene.add(ring);
      }
      go();
    },
    dispose() {
      cancelAnimationFrame(raf);
      observer.disconnect();
      controls.dispose();
      canvas.removeEventListener('pointerdown', onDown);
      canvas.removeEventListener('pointerup', onUp);
      textures.none?.dispose();
      textures.stale?.dispose();
      scene.traverse((o) => {
        o.geometry?.dispose();
        o.material?.dispose?.();
      });
      for (const f of floors.values()) [f.plain, f.hatched].forEach((m) => m.dispose());
      sun.shadow.map?.dispose();
      renderer.dispose();
      canvas.remove();
    },
  };
}
