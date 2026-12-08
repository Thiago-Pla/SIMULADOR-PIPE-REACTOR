// reactor_scene.js — Visor 3D Interactivo y Físicamente Reactivo para PipeSplash (FIUBA)
// Compatible con Three.js r160 via ES Modules (importmap).
// Cero asignaciones de memoria por cuadro en el bucle _tick (60 FPS) y liberación RAII completa.

import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';

const V2 = (x, y) => new THREE.Vector2(x, y);
const V3 = (x, y, z) => new THREE.Vector3(x, y, z);
const AXIS_Y = V3(0, 1, 0);
const AXIS_X = V3(1, 0, 0);

const COLOR_REACTANTS = new THREE.Color('#2563eb'); 
const COLOR_PRODUCT   = new THREE.Color('#10b981'); 
const COLOR_SPECIES_A = new THREE.Color('#38bdf8'); 
const COLOR_SPECIES_B = new THREE.Color('#fbbf24'); 
const COLOR_HOT       = new THREE.Color('#ef4444'); 
const COLOR_COOLANT   = new THREE.Color('#0284c7'); 
const COLOR_WARM_COOL = new THREE.Color('#f59e0b'); 
const COLOR_RUNAWAY   = new THREE.Color('#ff2200'); 
const COLOR_LED_OK    = new THREE.Color('#22c55e'); 
const COLOR_LED_STIFF = new THREE.Color('#f59e0b'); 
const COLOR_HIGHLIGHT = new THREE.Color('#38bdf8'); 
const COLOR_BLACK     = new THREE.Color('#000000');

function vesselPts(R, hb, H, ht, n = 16) {
  const p = [];
  for (let i = 0; i <= n; i++) {
    const a = (i / n) * Math.PI / 2;
    p.push(V2(R * Math.sin(a), hb * (1 - Math.cos(a))));
  }
  p.push(V2(R, H));
  for (let i = 1; i <= n; i++) {
    const a = (i / n) * Math.PI / 2;
    p.push(V2(R * Math.cos(a), H + ht * Math.sin(a)));
  }
  return p;
}

function vesselInnerRadius(y, R, hb) {
  const rMax = R * 0.95;
  if (y <= 0.0) return 0.0;
  if (y < hb) {
    const t = 1.0 - y / hb;
    return rMax * Math.sqrt(Math.max(0.0, 1.0 - t * t));
  }
  return rMax;
}

function tagPart(obj, partName) {
  obj.traverse((child) => {
    child.userData.part = partName;
  });
  return obj;
}

export class ReactorScene {
  constructor(canvas, container, onSelect, onSelectPart) {
    this.canvas = canvas;
    this.container = container;
    this.onSelect = onSelect;
    this.onSelectPart = onSelectPart;
    this.abortCtrl = new AbortController();
    this.reducedMotion =
      typeof window !== 'undefined' &&
      window.matchMedia &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    this.mode = 'gallery';
    this.selectedReactor = 'cstr';
    this.carouselBraked = false;
    this.zoomState = 1.0;
    this.lightMode = 'dusk';
    this.cutawayActive = false;
    this.highlightedPart = '';

    this.cur = {
      conversion: 0.5,
      theta: 0.3,
      thetaJ: 0.15,
      rateNorm: 0.3,
      runawayRisk: 0.0,
      boiling: 0.0,
      coolantFlow: 0.5,
      feedFlow: 1.0,
      agitator: 1.0,
      tMeasK: 320.0,
      tSpK: 320.0,
      fill: 0.82,
    };
    this.tgt = { ...this.cur };
    this.timeScale = 1.0;
    this.phase = '';
    this.stiffness = false;
    this.hotSpot = -1;
    this.lastEpoch = null;
    this._snapNextFrame = false;

    this.curAxialConv = new Float64Array(20);
    this.tgtAxialConv = new Float64Array(20);
    this.curAxialTheta = new Float64Array(20);
    this.tgtAxialTheta = new Float64Array(20);
    for (let i = 0; i < 20; i++) {
      this.curAxialConv[i] = i / 19.0;
      this.tgtAxialConv[i] = i / 19.0;
      this.curAxialTheta[i] = 0.25;
      this.tgtAxialTheta[i] = 0.25;
    }

    this._dummy = new THREE.Object3D();
    this._tmpVec = new THREE.Vector3();
    this._tmpVec2 = new THREE.Vector3();
    this._tmpVec3 = new THREE.Vector3();
    this._tmpScale = new THREE.Vector3();
    this._tmpQuat = new THREE.Quaternion();
    this._tmpQuatX = new THREE.Quaternion();
    this._tmpCol1 = new THREE.Color();
    this._tmpCol2 = new THREE.Color();
    this._tmpCol3 = new THREE.Color();

    // Detección adaptativa de capacidad de dispositivo (móviles / gama baja)
    const initW = container.clientWidth || window.innerWidth || 800;
    const initH = container.clientHeight || window.innerHeight || 600;
    const hwCores = typeof navigator !== 'undefined' ? (navigator.hardwareConcurrency || 8) : 8;
    const devMem = typeof navigator !== 'undefined' ? (navigator.deviceMemory || 8) : 8;
    this._isLowPower = initW < 768 || hwCores <= 4 || devMem <= 4;
    const maxDpr = this._isLowPower ? 1.0 : 1.5;
    this._currentDpr = Math.min(window.devicePixelRatio || 1, maxDpr);

    // Inicializar WebGL Renderer
    const renderer = (this.renderer = new THREE.WebGLRenderer({
      canvas,
      alpha: true,
      antialias: !this._isLowPower,
      powerPreference: this._isLowPower ? 'default' : 'high-performance',
    }));
    renderer.setPixelRatio(this._currentDpr);
    this.viewportW = initW;
    this.viewportH = initH;
    this.aspect = initW / Math.max(initH, 1);
    renderer.setSize(initW, initH, false);
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.35;
    renderer.localClippingEnabled = true;

    // Escena y cámara
    const scene = (this.scene = new THREE.Scene());
    this.camera = new THREE.PerspectiveCamera(28, this.aspect, 0.1, 100);
    this.camera.position.set(0, 0.05, 8.8);

    // Entorno reflectivo industrial (PMREM)
    const pmrem = new THREE.PMREMGenerator(renderer);
    this.envRT = pmrem.fromScene(new RoomEnvironment(), 0.04);
    scene.environment = this.envRT.texture;
    pmrem.dispose();

    this.hemiLight = new THREE.HemisphereLight(0xffffff, 0x0f172a, 1.45);
    scene.add(this.hemiLight);

    this.keyLight = new THREE.DirectionalLight(0xfff7ed, 2.2);
    this.keyLight.position.set(5, 8, 6);
    scene.add(this.keyLight);

    this.rimLight = new THREE.DirectionalLight(0x46c9bf, 1.6);
    this.rimLight.position.set(-5, 4, -4);
    scene.add(this.rimLight);

    this.fillLight = new THREE.DirectionalLight(0x38bdf8, 1.1);
    this.fillLight.position.set(0, -5, 4);
    scene.add(this.fillLight);

    // Plano de corte longitudinal frontal para Visión Interior
    this.cutPlane = new THREE.Plane(V3(0, 0, -1), 1000);

    this._initMaterials();
    this._buildReactors();
    this._buildStageAccents();
    this._initInteractions();

    this.clock = new THREE.Clock();
    this._disposed = false;
    this._pausedByVisibility = false;
    this._avgFrameMs = 16.6;
    this._slowFrames = 0;

    this._loop = (now) => {
      if (this._disposed || this._pausedByVisibility) {
        this.animId = 0;
        return;
      }
      this.animId = requestAnimationFrame(this._loop);
      const rawDt = this.clock.getDelta();
      const frameMs = rawDt * 1000.0;
      if (frameMs > 1.0 && frameMs < 250.0) {
        this._avgFrameMs = this._avgFrameMs * 0.92 + frameMs * 0.08;
        if (this._avgFrameMs > 40.0) {
          this._slowFrames += 1;
          if (this._slowFrames >= 90 && this._currentDpr > 0.75) {
            this._currentDpr = Math.max(0.75, +(this._currentDpr - 0.25).toFixed(2));
            this.renderer.setPixelRatio(this._currentDpr);
            this._slowFrames = 0;
          }
        } else {
          this._slowFrames = 0;
        }
      }
      this._tick(Math.min(rawDt, 0.08), now);
    };

    if (typeof document !== 'undefined') {
      document.addEventListener(
        'visibilitychange',
        () => {
          if (this._disposed) return;
          if (document.hidden) {
            this._pausedByVisibility = true;
            if (this.animId) {
              cancelAnimationFrame(this.animId);
              this.animId = 0;
            }
          } else {
            this._pausedByVisibility = false;
            this.clock.getDelta();
            if (!this.animId) {
              this.animId = requestAnimationFrame(this._loop);
            }
          }
        },
        { signal: this.abortCtrl.signal }
      );
    }

    this.animId = requestAnimationFrame(this._loop);

    this.ro = new ResizeObserver(() => this._resize());
    this.ro.observe(container);
  }

  _initMaterials() {
    const clip = [this.cutPlane];
    const m = (color, metalness = 0.65, roughness = 0.35, extra = {}) =>
      new THREE.MeshStandardMaterial({ color, metalness, roughness, ...extra });

    this.mat = {
      steel: m('#cbd5e1', 0.65, 0.35),
      pipeSteel: m('#cbd5e1', 0.65, 0.35),
      steelC: m('#cbd5e1', 0.65, 0.35, {
        clippingPlanes: clip,
        side: THREE.DoubleSide,
        transparent: false,
        opacity: 1.0,
        depthWrite: true,
      }),
      darkSteel: m('#475569', 0.60, 0.40, { clippingPlanes: clip, side: THREE.DoubleSide }),
      copper: m('#d97706', 0.80, 0.30, { clippingPlanes: clip }),
      motor: m('#94a3b8', 0.72, 0.30),
      shaft: m('#e2e8f0', 0.80, 0.22),
      blade: m('#cbd5e1', 0.75, 0.28),
      valveBody: m('#94a3b8', 0.72, 0.32),
      valveWheel: m('#e2e8f0', 0.78, 0.24),
      led: new THREE.MeshStandardMaterial({
        color: 0x22c55e,
        emissive: 0x22c55e,
        emissiveIntensity: 1.6,
        roughness: 0.2,
      }),
      liquidCstr: new THREE.MeshPhysicalMaterial({
        color: COLOR_REACTANTS.clone(),
        emissive: new THREE.Color(0x000000),
        emissiveIntensity: 0.0,
        roughness: 0.15,
        metalness: 0.08,
        transparent: true,
        opacity: 0.85,
        side: THREE.DoubleSide,
        clippingPlanes: clip,
      }),
      liquidBatch: new THREE.MeshPhysicalMaterial({
        color: COLOR_REACTANTS.clone(),
        emissive: new THREE.Color(0x000000),
        emissiveIntensity: 0.0,
        roughness: 0.15,
        metalness: 0.08,
        transparent: true,
        opacity: 0.85,
        side: THREE.DoubleSide,
        clippingPlanes: clip,
      }),
      jacket: new THREE.MeshStandardMaterial({
        color: COLOR_COOLANT.clone(),
        emissive: new THREE.Color(0x000000),
        emissiveIntensity: 0.0,
        roughness: 0.20,
        metalness: 0.25,
        transparent: true,
        opacity: 0.45,
        depthWrite: false,
        side: THREE.DoubleSide,
        clippingPlanes: clip,
      }),
      mercury: new THREE.MeshStandardMaterial({
        color: 0xef4444,
        emissive: 0xef4444,
        emissiveIntensity: 0.45,
        metalness: 0.4,
        roughness: 0.2,
      }),
      spMarker: new THREE.MeshStandardMaterial({
        color: 0xfbbf24,
        emissive: 0xf59e0b,
        emissiveIntensity: 0.9,
        metalness: 0.5,
        roughness: 0.2,
      }),
      bubble: new THREE.MeshStandardMaterial({
        color: 0xffffff,
        emissive: 0xbae6fd,
        emissiveIntensity: 0.3,
        roughness: 0.1,
        transparent: true,
        opacity: 0.78,
      }),
      steam: new THREE.MeshStandardMaterial({
        color: 0xe2e8f0,
        roughness: 0.9,
        transparent: true,
        opacity: 0.42,
        depthWrite: false,
      }),
      feedParticle: new THREE.MeshStandardMaterial({
        color: COLOR_REACTANTS.clone(),
        emissive: COLOR_REACTANTS.clone(),
        emissiveIntensity: 0.35,
        roughness: 0.2,
      }),
      outParticle: new THREE.MeshStandardMaterial({
        color: COLOR_PRODUCT.clone(),
        emissive: COLOR_PRODUCT.clone(),
        emissiveIntensity: 0.35,
        roughness: 0.2,
      }),
      coolantParticle: new THREE.MeshStandardMaterial({
        color: COLOR_COOLANT.clone(),
        emissive: COLOR_COOLANT.clone(),
        emissiveIntensity: 0.4,
        roughness: 0.2,
      }),
      hotSpotTorus: new THREE.MeshStandardMaterial({
        color: 0xff3b1f,
        emissive: 0xff2200,
        emissiveIntensity: 1.8,
        transparent: true,
        opacity: 0.9,
      }),
      runawayHalo: new THREE.MeshBasicMaterial({
        color: 0xff2200,
        transparent: true,
        opacity: 0.0,
        side: THREE.BackSide,
        depthWrite: false,
      }),
    };
  }

  _buildStageAccents() {
    // Sombra radial suave en el piso para anclar el equipo sobre el fondo oscuro
    const canvas = document.createElement('canvas');
    canvas.width = 256;
    canvas.height = 256;
    const ctx = canvas.getContext('2d');
    if (ctx) {
      const grad = ctx.createRadialGradient(128, 128, 6, 128, 128, 124);
      grad.addColorStop(0.0, 'rgba(0, 0, 0, 0.52)');
      grad.addColorStop(0.5, 'rgba(0, 0, 0, 0.22)');
      grad.addColorStop(1.0, 'rgba(0, 0, 0, 0.0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, 256, 256);
    }
    this.groundShadowTex = new THREE.CanvasTexture(canvas);
    const shadowMat = new THREE.MeshBasicMaterial({
      map: this.groundShadowTex,
      transparent: true,
      depthWrite: false,
      opacity: 0.9,
    });
    const shadowGeo = new THREE.PlaneGeometry(4.2, 4.2);
    this.groundShadow = new THREE.Mesh(shadowGeo, shadowMat);
    this.groundShadow.rotation.x = -Math.PI / 2;
    this.groundShadow.position.set(0, -2.08, 0);
    this.groundShadow.userData.noPick = true;
    this.groundShadow.visible = false;
    this.scene.add(this.groundShadow);
  }

  _cyl(par, r, h, mat, x = 0, y = 0, z = 0, seg = 28) {
    const o = new THREE.Mesh(new THREE.CylinderGeometry(r, r, h, seg), mat);
    o.position.set(x, y, z);
    par.add(o);
    return o;
  }

  _ring(par, rIn, rOut, h, mat, y = 0, seg = 36) {
    const hh = h * 0.5;
    const pts = [
      V2(rIn, y + hh),
      V2(rIn, y - hh),
      V2(rIn, y - hh),
      V2(rOut, y - hh),
      V2(rOut, y - hh),
      V2(rOut, y + hh),
      V2(rOut, y + hh),
      V2(rIn, y + hh),
    ];
    const o = new THREE.Mesh(new THREE.LatheGeometry(pts, seg), mat);
    par.add(o);
    return o;
  }

  _createLiquidGeometry(angSegs = 44, sideRings = 24, topRings = 10) {
    const stride = angSegs;
    const totalRings = 2 + sideRings + topRings;
    const vertCount = totalRings * stride;
    const positions = new Float32Array(vertCount * 3);
    const indices = [];

    // Fondo plano interior (entre anillo 0 y anillo 1)
    for (let j = 0; j < angSegs; j++) {
      const jn = (j + 1) % angSegs;
      indices.push(stride + j, stride + jn, jn);
    }

    // Pared lateral curva/cilíndrica (anillos 2 .. 2 + sideRings - 1)
    for (let r = 2; r < 2 + sideRings - 1; r++) {
      const row0 = r * stride;
      const row1 = (r + 1) * stride;
      for (let j = 0; j < angSegs; j++) {
        const jn = (j + 1) % angSegs;
        indices.push(row0 + j, row1 + j, row0 + jn);
        indices.push(row1 + j, row1 + jn, row0 + jn);
      }
    }

    // Superficie libre y menisco de vórtice (anillos 2 + sideRings .. totalRings - 1)
    const topStart = 2 + sideRings;
    for (let r = topStart; r < totalRings - 1; r++) {
      const row0 = r * stride;
      const row1 = (r + 1) * stride;
      const isCenterNext = r + 1 === totalRings - 1;
      for (let j = 0; j < angSegs; j++) {
        const jn = (j + 1) % angSegs;
        indices.push(row0 + j, row1 + j, row0 + jn);
        if (!isCenterNext) {
          indices.push(row1 + j, row1 + jn, row0 + jn);
        }
      }
    }

    const geom = new THREE.BufferGeometry();
    geom.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    geom.setIndex(indices);

    const cosTable = new Float32Array(angSegs);
    const sinTable = new Float32Array(angSegs);
    for (let j = 0; j < angSegs; j++) {
      const a = (j / angSegs) * Math.PI * 2;
      cosTable[j] = Math.cos(a);
      sinTable[j] = Math.sin(a);
    }

    return { geom, angSegs, sideRings, topRings, cosTable, sinTable };
  }

  _updateLiquidMesh(grp, fillLvl, agit) {
    const info = grp.userData.liqInfo;
    const params = grp.userData.liqParams;
    if (!info || !params) return;

    const clampedFill = Math.max(0.015, Math.min(1.0, fillLvl));
    const clampedAgit = Math.max(0.0, Math.min(1.5, agit));
    if (
      Math.abs(clampedFill - grp.userData.lastLiqFill) < 0.0008 &&
      Math.abs(clampedAgit - grp.userData.lastLiqAgit) < 0.002
    ) {
      return;
    }
    grp.userData.lastLiqFill = clampedFill;
    grp.userData.lastLiqAgit = clampedAgit;

    const { geom, angSegs, sideRings, topRings, cosTable, sinTable } = info;
    const { R, hb, maxLiqH, yBot } = params;
    const yTop = yBot + clampedFill * maxLiqH;
    const availH = Math.max(0.005, yTop - yBot);
    const rBot = vesselInnerRadius(yBot, R, hb);
    const rTop = vesselInnerRadius(yTop, R, hb);
    const vortexDepth = Math.min(availH * 0.55, 0.01 + 0.25 * clampedAgit * clampedAgit);

    const posAttr = geom.getAttribute('position');
    const arr = posAttr.array;

    const writeRing = (ringIdx, rad, yVal) => {
      let base = ringIdx * angSegs * 3;
      for (let j = 0; j < angSegs; j++) {
        arr[base] = rad * cosTable[j];
        arr[base + 1] = yVal;
        arr[base + 2] = rad * sinTable[j];
        base += 3;
      }
    };

    writeRing(0, 0.0, yBot);
    writeRing(1, rBot, yBot);

    for (let i = 0; i < sideRings; i++) {
      const u = i / (sideRings - 1);
      const t = Math.pow(u, 1.35);
      const y = yBot + t * availH;
      const r = vesselInnerRadius(y, R, hb);
      writeRing(2 + i, r, y);
    }

    const topStart = 2 + sideRings;
    for (let m = 0; m < topRings; m++) {
      const rho = 1.0 - m / (topRings - 1);
      const r = rTop * rho;
      const y = yTop - vortexDepth * (1.0 - rho * rho);
      writeRing(topStart + m, r, y);
    }

    posAttr.needsUpdate = true;
    geom.computeVertexNormals();
    geom.computeBoundingSphere();
  }

  _bolts(par, R, y, n, rb, mat) {
    const im = new THREE.InstancedMesh(new THREE.CylinderGeometry(rb, rb, 0.08, 6), mat, n);
    const d = this._dummy;
    d.scale.setScalar(1);
    d.rotation.set(0, 0, 0);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * Math.PI * 2;
      d.position.set(R * Math.cos(a), y, R * Math.sin(a));
      d.updateMatrix();
      im.setMatrixAt(i, d.matrix);
    }
    par.add(im);
    return im;
  }

  _pipe(par, pts, r, mat = this.mat.pipeSteel) {
    const curve = new THREE.CatmullRomCurve3(pts, false, 'centripetal');
    const o = new THREE.Mesh(new THREE.TubeGeometry(curve, 48, r, 16), mat);
    par.add(o);
    return { curve, mesh: o };
  }

  _createCurveParticles(par, curve, count, mat, radius = 0.032) {
    const im = new THREE.InstancedMesh(new THREE.SphereGeometry(radius, 8, 6), mat, count);
    par.add(im);
    return {
      im,
      curve,
      count,
      phases: Float32Array.from({ length: count }, (_, i) => i / count),
    };
  }

  _buildReactors() {
    this.batchGroup = this._buildVessel('batch');
    this.cstrGroup  = this._buildVessel('cstr');
    this.pfrGroup   = this._buildPfr();

    this.scene.add(this.batchGroup);
    this.scene.add(this.cstrGroup);
    this.scene.add(this.pfrGroup);
  }

  _buildVessel(type) {
    const g = new THREE.Group();
    g.name = type;
    const inner = new THREE.Group();
    g.add(inner);

    const M = this.mat;
    const R = 1.05, hb = 0.4, H = 2.0, ht = 0.45;

    // 1. Cuerpo del recipiente con fondo toriesférico y domo (part: 'vessel')
    const vesselPart = new THREE.Group();
    const body = new THREE.Mesh(new THREE.LatheGeometry(vesselPts(R, hb, H, ht, 16), 48), M.steelC);
    body.renderOrder = 3;
    vesselPart.add(body);
    this._ring(vesselPart, R * 0.99, R * 1.06, 0.1, M.darkSteel, H * 0.5, 36);
    this._bolts(vesselPart, R * 1.03, H * 0.5 + 0.05, 20, 0.035, M.darkSteel);

    // Deflectores internos (baffles)
    for (let i = 0; i < 4; i++) {
      const a = (i / 4) * Math.PI * 2;
      const b = new THREE.Mesh(new THREE.BoxGeometry(0.06, 1.35, 0.12), M.steelC);
      b.position.set(Math.cos(a) * (R * 0.88), 1.0, Math.sin(a) * (R * 0.88));
      b.rotation.y = -a;
      vesselPart.add(b);
    }

    // Patas de soporte unidas físicamente al cabezal inferior toriesférico con collarines de anclaje
    const legU = 0.78;
    const legR = R * legU;
    const cosA = Math.sqrt(1.0 - legU * legU);
    const yDome = hb * (1.0 - cosA);
    const dyDr = (hb / R) * (legU / cosA);
    const legYBot = -0.90;
    const legYTop = 0.168;
    const legH = legYTop - legYBot;
    const legYCenter = 0.5 * (legYTop + legYBot);
    const padGeom = new THREE.CylinderGeometry(0.092, 0.098, 0.055, 16);

    for (let i = 0; i < 4; i++) {
      const a = (i / 4) * Math.PI * 2 + Math.PI / 4;
      const cosAng = Math.cos(a);
      const sinAng = Math.sin(a);
      const lx = legR * cosAng;
      const lz = legR * sinAng;

      this._cyl(vesselPart, 0.055, legH, M.steel, lx, legYCenter, lz, 12);
      this._cyl(vesselPart, 0.11, 0.04, M.darkSteel, lx, legYBot, lz, 12);

      const pad = new THREE.Mesh(padGeom, M.darkSteel);
      pad.position.set(lx, yDome, lz);
      const padNormal = V3(-dyDr * cosAng, 1.0, -dyDr * sinAng).normalize();
      pad.quaternion.setFromUnitVectors(AXIS_Y, padNormal);
      vesselPart.add(pad);
    }

    // Halo envolvente para alerta de Runaway
    const haloMesh = new THREE.Mesh(new THREE.SphereGeometry(R * 1.38, 24, 18), M.runawayHalo.clone());
    haloMesh.position.y = H * 0.5;
    vesselPart.add(haloMesh);
    g.userData.haloMat = haloMesh.material;

    tagPart(vesselPart, 'vessel');
    inner.add(vesselPart);

    // 2. Motorreductor, eje, impulsores y LED de estado (part: 'agitator')
    const agitatorPart = new THREE.Group();
    const motY = H + ht;
    this._cyl(agitatorPart, 0.32, 0.22, M.darkSteel, 0, motY + 0.11, 0);
    this._cyl(agitatorPart, 0.22, 0.45, M.motor, 0, motY + 0.44, 0);
    this._cyl(agitatorPart, 0.24, 0.08, M.darkSteel, 0, motY + 0.70, 0);

    const ledMesh = new THREE.Mesh(new THREE.SphereGeometry(0.048, 12, 10), M.led.clone());
    ledMesh.position.set(0.24, motY + 0.46, 0.12);
    agitatorPart.add(ledMesh);
    g.userData.ledMat = ledMesh.material;

    const agGroup = new THREE.Group();
    this._cyl(agGroup, 0.035, H + 0.4, M.shaft, 0, (H + 0.4) / 2 - 0.1, 0, 16);
    for (let l = 0; l < 3; l++) {
      for (let b = 0; b < 2; b++) {
        const blade = new THREE.Mesh(new THREE.BoxGeometry(0.55, 0.06, 0.025), M.blade);
        const ang = b * Math.PI + l * 0.4;
        blade.position.set(Math.cos(ang) * 0.28, 0.35 + l * 0.55, Math.sin(ang) * 0.28);
        blade.rotation.set(0.3, -ang, 0);
        agGroup.add(blade);
      }
    }
    agitatorPart.add(agGroup);
    tagPart(agitatorPart, 'agitator');
    inner.add(agitatorPart);
    g.userData.agitator = agGroup;

    // 3. Volumen de líquido con nivel local + menisco de vórtice (part: 'vessel')
    const liqMat = type === 'cstr' ? M.liquidCstr : M.liquidBatch;
    const liqGroup = new THREE.Group();
    const maxLiqH = H * 0.92;
    const liqInfo = this._createLiquidGeometry();
    const liqMesh = new THREE.Mesh(liqInfo.geom, liqMat);
    liqMesh.renderOrder = 2;
    liqGroup.add(liqMesh);

    tagPart(liqGroup, 'vessel');
    inner.add(liqGroup);
    g.userData.liqGroup = liqGroup;
    g.userData.liqMesh = liqMesh;
    g.userData.liqInfo = liqInfo;
    g.userData.liqParams = { R, hb, maxLiqH, yBot: 0.04 };
    g.userData.lastLiqFill = -1;
    g.userData.lastLiqAgit = -1;
    this._updateLiquidMesh(g, type === 'batch' ? 0.85 : 0.82, 0.8);

    // 4. Camisa térmica + Partículas de refrigerante en espiral (part: 'jacket')
    const jacketPart = new THREE.Group();
    const jacketGeom = new THREE.CylinderGeometry(R * 1.15, R * 1.15, 1.20, 36, 1, true);
    const jacketMesh = new THREE.Mesh(jacketGeom, M.jacket);
    jacketMesh.position.y = 1.02;
    jacketMesh.renderOrder = 4;
    jacketPart.add(jacketMesh);

    const coolCount = 36;
    const coolIm = new THREE.InstancedMesh(new THREE.SphereGeometry(0.026, 8, 6), M.coolantParticle, coolCount);
    jacketPart.add(coolIm);
    g.userData.jacketParticles = {
      im: coolIm,
      data: Array.from({ length: coolCount }, (_, i) => ({
        ang: (i / coolCount) * Math.PI * 4,
        u: i / coolCount,
        r: R * 1.09,
      })),
      y0: 0.45,
      y1: 1.59,
    };

    tagPart(jacketPart, 'jacket');
    inner.add(jacketPart);
    g.userData.jacketMesh = jacketMesh;

    // 5. Válvula neumática de control PID en línea de refrigerante (part: 'valve')
    const valveGrp = new THREE.Group();
    valveGrp.position.set(R * 1.22, H * 0.45, 0);
    this._cyl(valveGrp, 0.085, 0.18, M.valveBody, 0, 0, 0, 16).rotation.z = Math.PI / 2;
    const stem = this._cyl(valveGrp, 0.022, 0.24, M.steel, 0, 0.12, 0);
    const wheel = this._cyl(valveGrp, 0.14, 0.035, M.valveWheel, 0, 0.24, 0, 20);
    tagPart(valveGrp, 'valve');
    inner.add(valveGrp);
    g.userData.valveStem = stem;
    g.userData.valveWheel = wheel;

    // 7. Cañerías de Alimentación y Descarga con partículas de flujo (part: 'feed')
    const feedPart = new THREE.Group();
    const inPipe = this._pipe(
      feedPart,
      [V3(-1.8, H + 0.58, 0), V3(-0.9, H + 0.58, 0), V3(-0.6, H + 0.35, 0), V3(-0.52, H - 0.05, 0)],
      0.072
    );
    const inFlow = this._createCurveParticles(feedPart, inPipe.curve, 14, M.feedParticle, 0.032);
    g.userData.inFlow = inFlow;

    if (type === 'cstr') {
      const outPipe = this._pipe(
        feedPart,
        [V3(R * 0.85, 0.25, 0), V3(1.35, 0.2, 0), V3(1.95, 0.15, 0)],
        0.072
      );
      const outMat = M.outParticle.clone();
      const outFlow = this._createCurveParticles(feedPart, outPipe.curve, 14, outMat, 0.032);
      g.userData.outFlow = outFlow;
      g.userData.outFlowMat = outMat;
    } else {
      const drainPipe = this._pipe(
        feedPart,
        [V3(0, 0.02, 0), V3(0, -0.35, 0), V3(0.35, -0.45, 0), V3(1.15, -0.45, 0)],
        0.072
      );
      // Válvula esférica inferior de descarga de lote
      const drainValveBody = new THREE.Mesh(new THREE.SphereGeometry(0.12, 14, 12), M.valveBody);
      drainValveBody.position.set(0.18, -0.41, 0);
      feedPart.add(drainValveBody);
      const drainHandle = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.035, 0.05), M.valveWheel);
      drainHandle.position.set(0.18, -0.28, 0.06);
      feedPart.add(drainHandle);
      g.userData.drainHandle = drainHandle;

      const outMat = M.outParticle.clone();
      const outFlow = this._createCurveParticles(feedPart, drainPipe.curve, 12, outMat, 0.032);
      g.userData.outFlow = outFlow;
      g.userData.outFlowMat = outMat;
    }
    tagPart(feedPart, 'feed');
    inner.add(feedPart);

    // 8. Venteo superior de vapor por ebullición (part: 'vessel')
    const ventX = 0.58, ventY = H + ht * 0.82;
    this._cyl(vesselPart, 0.065, 0.24, M.darkSteel, ventX, ventY, 0, 12);
    const steamCount = 18;
    const steamIm = new THREE.InstancedMesh(new THREE.SphereGeometry(0.055, 8, 6), M.steam, steamCount);
    steamIm.count = 0;
    inner.add(steamIm);
    g.userData.steam = {
      im: steamIm,
      data: Array.from({ length: steamCount }, (_, i) => ({
        ph: i / steamCount,
        dx: (Math.random() - 0.5) * 0.18,
        dz: (Math.random() - 0.5) * 0.18,
      })),
      x0: ventX,
      y0: ventY + 0.12,
    };

    // 9. Partículas de ebullición nucleada
    const bubCount = 64;
    const bubIm = new THREE.InstancedMesh(new THREE.SphereGeometry(0.028, 8, 6), M.bubble, bubCount);
    bubIm.count = 0;
    inner.add(bubIm);
    g.userData.bubbles = {
      im: bubIm,
      data: Array.from({ length: bubCount }, () => {
        const ang = Math.random() * Math.PI * 2;
        const rad = (0.25 + 0.72 * Math.sqrt(Math.random())) * R * 0.85;
        return {
          x: Math.cos(ang) * rad,
          z: Math.sin(ang) * rad,
          y0: 0.12,
          y1: H * 0.82,
          sp: 0.35 + Math.random() * 0.45,
          ph: Math.random(),
        };
      }),
    };

    // 10. Trazadores de especies químicas (A + B -> P)
    const tracerCount = 140;
    const tracerGeom = new THREE.SphereGeometry(0.036, 8, 6);
    const tracerMat = new THREE.MeshStandardMaterial({
      roughness: 0.2,
      metalness: 0.1,
    });
    const tracerIm = new THREE.InstancedMesh(tracerGeom, tracerMat, tracerCount);
    tracerIm.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(tracerCount * 3), 3);
    tagPart(tracerIm, 'vessel');
    inner.add(tracerIm);
    g.userData.tracers = {
      im: tracerIm,
      data: Array.from({ length: tracerCount }, (_, i) => ({
        r: 0.12 + Math.random() * (R * 0.72),
        ang: Math.random() * Math.PI * 2,
        y: 0.2 + Math.random() * (H * 0.72),
        vY: (Math.random() - 0.5) * 0.35,
        species: i % 2 === 0 ? 'A' : 'B',
      })),
    };

    inner.position.y = -1.15;
    return g;
  }

  _buildPfr() {
    const g = new THREE.Group();
    g.name = 'pfr';
    const inner = new THREE.Group();
    g.add(inner);

    const M = this.mat;
    const R = 0.85, H = 2.8;

    // 1. Carcasa exterior y deflectores (part: 'jacket')
    const shellPart = new THREE.Group();
    const pfrShell = new THREE.Mesh(new THREE.CylinderGeometry(R, R, H, 36, 1, true), M.steelC);
    pfrShell.position.y = H * 0.5;
    pfrShell.renderOrder = 3;
    shellPart.add(pfrShell);
    this._ring(shellPart, R * 0.99, R * 1.08, 0.1, M.darkSteel, H * 0.5, 36);
    this._bolts(shellPart, R * 1.04, H * 0.5 + 0.05, 18, 0.035, M.darkSteel);

    // Camisa translúcida interna de carcasa para visualizar temperatura de refrigerante Tj
    const shellFluid = new THREE.Mesh(
      new THREE.CylinderGeometry(R * 0.96, R * 0.96, H * 0.92, 32, 1, true),
      M.jacket
    );
    shellFluid.position.y = H * 0.5;
    shellFluid.renderOrder = 2;
    shellPart.add(shellFluid);

    // Partículas de refrigerante en contracorriente (ascendentes por carcasa)
    const coolCount = 44;
    const coolIm = new THREE.InstancedMesh(new THREE.SphereGeometry(0.025, 8, 6), M.coolantParticle, coolCount);
    shellPart.add(coolIm);
    g.userData.shellCoolant = {
      im: coolIm,
      data: Array.from({ length: coolCount }, (_, i) => {
        const a = (i / coolCount) * Math.PI * 6;
        const r = 0.2 + (i % 5) * 0.13;
        return { x: Math.cos(a) * r, z: Math.sin(a) * r, u: i / coolCount };
      }),
      y0: 0.2,
      y1: H - 0.2,
    };

    tagPart(shellPart, 'jacket');
    inner.add(shellPart);

    // Cabezales toriesféricos superior e inferior (part: 'tubes')
    const headsPart = new THREE.Group();
    const domeGeom = new THREE.SphereGeometry(R, 32, 16, 0, Math.PI * 2, 0, Math.PI / 2.2);
    const topDome = new THREE.Mesh(domeGeom, M.darkSteel);
    topDome.position.y = H;
    headsPart.add(topDome);

    const botDome = new THREE.Mesh(domeGeom, M.darkSteel);
    botDome.position.y = 0;
    botDome.rotation.x = Math.PI;
    headsPart.add(botDome);
    tagPart(headsPart, 'tubes');
    inner.add(headsPart);

    // Válvula de control PID de refrigerante en PFR (part: 'valve')
    const valveGrp = new THREE.Group();
    valveGrp.position.set(R * 1.15, H * 0.35, 0);
    this._cyl(valveGrp, 0.08, 0.16, M.valveBody, 0, 0, 0, 16).rotation.z = Math.PI / 2;
    const stem = this._cyl(valveGrp, 0.02, 0.22, M.steel, 0, 0.11, 0);
    const wheel = this._cyl(valveGrp, 0.13, 0.032, M.valveWheel, 0, 0.22, 0, 18);
    tagPart(valveGrp, 'valve');
    inner.add(valveGrp);
    g.userData.valveStem = stem;
    g.userData.valveWheel = wheel;

    // Cañerías entrada superior (z = 0) y salida inferior (z = L) (part: 'feed')
    const feedPart = new THREE.Group();
    const inPipe = this._pipe(
      feedPart,
      [V3(-1.4, H + 0.8, 0), V3(-0.4, H + 0.8, 0), V3(0, H + 0.5, 0), V3(0, H + 0.1, 0)],
      0.08
    );
    const outPipe = this._pipe(
      feedPart,
      [V3(0, -0.1, 0), V3(0, -0.4, 0), V3(0.5, -0.6, 0), V3(1.3, -0.6, 0)],
      0.08
    );
    g.userData.inFlow = this._createCurveParticles(feedPart, inPipe.curve, 12, M.feedParticle, 0.032);
    const outMat = M.outParticle.clone();
    g.userData.outFlow = this._createCurveParticles(feedPart, outPipe.curve, 12, outMat, 0.032);
    g.userData.outFlowMat = outMat;
    tagPart(feedPart, 'feed');
    inner.add(feedPart);

    // Haz multitubular: 19 tubos x 20 celdas axiales = 380 segmentos
    // Celda s = 0 en el TOPE (entrada z = 0) -> Celda s = 19 en el FONDO (salida z = L)
    const tubeCoords = [[0, 0]];
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2;
      tubeCoords.push([0.28 * Math.cos(a), 0.28 * Math.sin(a)]);
    }
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2;
      tubeCoords.push([0.56 * Math.cos(a), 0.56 * Math.sin(a)]);
    }

    const segHeight = (H * 0.88) / 20.0;
    const segGeom = new THREE.CylinderGeometry(0.045, 0.045, segHeight * 0.94, 10);
    const totalInst = tubeCoords.length * 20;
    const tubeMat = new THREE.MeshStandardMaterial({ roughness: 0.2, metalness: 0.15 });
    const tubeIm = new THREE.InstancedMesh(segGeom, tubeMat, totalInst);
    tubeIm.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(totalInst * 3), 3);

    const d = this._dummy;
    d.scale.setScalar(1);
    d.rotation.set(0, 0, 0);

    let idx = 0;
    for (let s = 0; s < 20; s++) {
      // s=0 arriba (entrada), s=19 abajo (salida)
      const yPos = 0.16 + (19 - s + 0.5) * segHeight;
      for (const [tx, tz] of tubeCoords) {
        d.position.set(tx, yPos, tz);
        d.updateMatrix();
        tubeIm.setMatrixAt(idx, d.matrix);
        idx++;
      }
    }
    tubeIm.instanceMatrix.needsUpdate = true;
    tagPart(tubeIm, 'tubes');
    inner.add(tubeIm);
    g.userData.tubeIm = tubeIm;
    g.userData.tubeMat = tubeMat;
    g.userData.tubeCount = tubeCoords.length;

    // Partículas de flujo pistón descendiendo dentro de los tubos
    const plugCount = tubeCoords.length * 4;
    const plugIm = new THREE.InstancedMesh(
      new THREE.SphereGeometry(0.028, 8, 6),
      new THREE.MeshStandardMaterial({ roughness: 0.15 }),
      plugCount
    );
    plugIm.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(plugCount * 3), 3);
    tagPart(plugIm, 'tubes');
    inner.add(plugIm);
    g.userData.plugParticles = {
      im: plugIm,
      coords: tubeCoords,
      phases: Float32Array.from({ length: plugCount }, (_, i) => (i / plugCount) % 1.0),
      yTop: 0.16 + 20 * segHeight,
      yBot: 0.16,
    };

    // Anillo toroidal indicador de Hot-Spot (part: 'hotspot')
    const torusGeom = new THREE.TorusGeometry(R * 0.74, 0.045, 16, 32);
    torusGeom.rotateX(Math.PI / 2);
    const hotSpotMesh = new THREE.Mesh(torusGeom, M.hotSpotTorus);
    hotSpotMesh.visible = false;
    tagPart(hotSpotMesh, 'hotspot');
    inner.add(hotSpotMesh);
    g.userData.hotSpotMesh = hotSpotMesh;

    inner.position.y = -1.45;
    return g;
  }

  _initInteractions() {
    const container = this.container;
    const signal = this.abortCtrl.signal;

    this.homeQuat = new THREE.Quaternion().setFromEuler(new THREE.Euler(0.12, 0.55, 0, 'YXZ'));
    this.spinQuat = this.homeQuat.clone();
    this.targetSpinQuat = this.homeQuat.clone();
    this.carouselAngle = 0;
    this.turnQueue = 0;
    this.resetRequested = false;

    let isDragging = false;
    let downX = 0, downY = 0;
    let lastX = 0, lastY = 0;
    const activePointers = new Map();
    let pinchDist = 0;
    let wasPinching = false;
    const raycaster = new THREE.Raycaster();
    const mouse = new THREE.Vector2();

    const getHits = (e) => {
      const rect = container.getBoundingClientRect();
      mouse.set(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1
      );
      raycaster.setFromCamera(mouse, this.camera);
      return raycaster.intersectObjects(this.scene.children, true);
    };

    const isNoPick = (obj) => {
      let cur = obj;
      while (cur && cur !== this.scene) {
        if (cur.userData && cur.userData.noPick) return true;
        cur = cur.parent;
      }
      return false;
    };

    const raycastReactor = (e) => {
      const hits = getHits(e);
      for (const hit of hits) {
        if (isNoPick(hit.object)) continue;
        let obj = hit.object;
        while (obj && obj.parent && obj.parent !== this.scene) obj = obj.parent;
        if (obj && obj.visible && (obj.name === 'cstr' || obj.name === 'batch' || obj.name === 'pfr')) {
          return obj.name;
        }
      }
      return null;
    };

    const raycastPart = (e) => {
      const hits = getHits(e);
      for (const hit of hits) {
        if (isNoPick(hit.object)) continue;
        let obj = hit.object;
        // Verificar que pertenezca al reactor activo y sea visible
        let root = obj;
        while (root && root.parent && root.parent !== this.scene) root = root.parent;
        if (!root || !root.visible || root.name !== this.selectedReactor) continue;

        let cur = obj;
        while (cur && cur !== this.scene) {
          if (cur.userData && cur.userData.part) {
            return cur.userData.part;
          }
          cur = cur.parent;
        }
      }
      return null;
    };

    container.addEventListener('pointerdown', (e) => {
      activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (activePointers.size === 2) {
        isDragging = false;
        wasPinching = true;
        const pts = Array.from(activePointers.values());
        pinchDist = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
        return;
      }
      if (activePointers.size === 1) {
        wasPinching = false;
        isDragging = true;
        downX = lastX = e.clientX;
        downY = lastY = e.clientY;
        if (this.mode === 'gallery') {
          const hit = raycastReactor(e);
          if (hit && this.onSelect) {
            this.onSelect(hit);
          }
        }
      }
    }, { signal });

    window.addEventListener('pointermove', (e) => {
      if (activePointers.has(e.pointerId)) {
        activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      }
      if (activePointers.size === 2) {
        const pts = Array.from(activePointers.values());
        const newDist = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
        if (pinchDist > 4 && newDist > 4 && this.mode === 'operating') {
          const factor = newDist / pinchDist;
          this.zoomState = Math.max(0.55, Math.min(3.4, this.zoomState * factor));
        }
        pinchDist = newDist;
        return;
      }
      if (!isDragging) {
        if (this.mode === 'operating') {
          const hoveredPart = raycastPart(e);
          container.style.cursor = hoveredPart ? 'pointer' : 'grab';
        } else {
          const hoveredReactor = raycastReactor(e);
          container.style.cursor = hoveredReactor ? 'pointer' : 'grab';
        }
        return;
      }
      container.style.cursor = 'grabbing';
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      lastX = e.clientX;
      lastY = e.clientY;

      const k = Math.PI / 380;
      this._tmpQuat.setFromAxisAngle(AXIS_Y, dx * k);
      this._tmpQuatX.setFromAxisAngle(AXIS_X, dy * k);
      this.targetSpinQuat.premultiply(this._tmpQuat).premultiply(this._tmpQuatX);
    }, { signal });

    const onPointerEnd = (e) => {
      activePointers.delete(e.pointerId);
      if (activePointers.size < 2) {
        pinchDist = 0;
      }
      if (activePointers.size === 1) {
        const [rem] = activePointers.values();
        lastX = rem.x;
        lastY = rem.y;
        isDragging = false;
        return;
      }
      if (!isDragging) {
        if (activePointers.size === 0) wasPinching = false;
        container.style.cursor = 'grab';
        return;
      }
      isDragging = false;
      container.style.cursor = 'grab';
      const moved = Math.hypot(e.clientX - downX, e.clientY - downY);
      if (!wasPinching && this.mode === 'operating' && moved < 6 && this.onSelectPart) {
        const part = raycastPart(e);
        if (part) {
          this.setHighlightPart(part);
          this.onSelectPart(part);
        }
      }
      if (activePointers.size === 0) {
        wasPinching = false;
      }
    };

    window.addEventListener('pointerup', onPointerEnd, { signal });
    window.addEventListener('pointercancel', onPointerEnd, { signal });
  }

  // --- API PÚBLICA INVOCADA DESDE RUST/YEW ---

  setView(mode, selectedReactor, carouselBraked, zoomState) {
    const wasGallery = this.mode === 'gallery';
    const reactorChanged = this.selectedReactor !== selectedReactor;
    this.mode = mode;
    this.selectedReactor = selectedReactor;
    this.carouselBraked = Boolean(carouselBraked);
    this.zoomState = typeof zoomState === 'number' ? zoomState : 1.0;

    if (mode === 'gallery') {
      this.setCutaway(false);
      this.setHighlightPart('');
      this.targetSpinQuat.copy(this.homeQuat);
    } else {
      if (wasGallery || reactorChanged) {
        this._snapNextFrame = true;
        this.spinQuat.copy(this.homeQuat);
        this.targetSpinQuat.copy(this.homeQuat);
        this.turnQueue = 0;
        const activeGrp =
          selectedReactor === 'cstr'
            ? this.cstrGroup
            : selectedReactor === 'batch'
            ? this.batchGroup
            : this.pfrGroup;
        if (activeGrp) activeGrp.position.set(0, 0, 0);
      }
      this.setCutaway(this.cutawayActive);
    }
  }

  setTheme(lightMode) {
    this.lightMode = lightMode;
    const isDay = lightMode === 'day';
    this.renderer.toneMappingExposure = 1.35;
    this.hemiLight.groundColor.setHex(isDay ? 0x162433 : 0x0f172a);
    this.hemiLight.intensity = isDay ? 1.5 : 1.45;
    this.keyLight.color.setHex(0xfff7ed);
    this.keyLight.intensity = 2.2;
    this.rimLight.color.setHex(0x46c9bf);
    this.rimLight.intensity = 1.6;
    this.fillLight.color.setHex(isDay ? 0x67e8f9 : 0x38bdf8);
    this.fillLight.intensity = 1.1;
  }

  setCutaway(on) {
    const shouldCut = this.mode === 'operating' && Boolean(on);
    this.cutawayActive = shouldCut;
    if (!shouldCut) {
      this.cutPlane.normal.set(0, 0, -1);
      this.cutPlane.constant = 1000.0;
    } else {
      this.cutPlane.constant = 0.0;
    }

    const shellTranslucent = this.mode === 'operating' && !shouldCut;
    const prevTrans = this.mat.steelC.transparent;
    this.mat.steelC.transparent = shellTranslucent;
    this.mat.steelC.opacity = shellTranslucent ? 0.48 : 1.0;
    this.mat.steelC.depthWrite = !shellTranslucent;
    if (prevTrans !== shellTranslucent) {
      this.mat.steelC.needsUpdate = true;
    }

    const op = shouldCut ? 0.52 : 0.85;
    this.mat.liquidCstr.opacity = op;
    this.mat.liquidBatch.opacity = op;
    this.mat.liquidCstr.roughness = shouldCut ? 0.05 : 0.15;
    this.mat.liquidBatch.roughness = shouldCut ? 0.05 : 0.15;
    this.mat.jacket.opacity = shouldCut ? 0.24 : 0.45;
  }

  setHighlightPart(part) {
    this.highlightedPart = part || '';
  }

  turn(deg) {
    this.turnQueue += (deg * Math.PI) / 180.0;
  }

  resetView() {
    this.resetRequested = true;
  }

  applyFrame(f) {
    if (!f) return;
    this.tgt.conversion  = f.conversion ?? 0.5;
    this.tgt.theta       = f.theta ?? 0.3;
    this.tgt.thetaJ      = f.thetaJ ?? 0.15;
    this.tgt.rateNorm    = f.rateNorm ?? 0.3;
    this.tgt.runawayRisk = f.runawayRisk ?? 0.0;
    this.tgt.boiling     = f.boiling ?? 0.0;
    this.tgt.coolantFlow = f.coolantFlow ?? 0.5;
    this.tgt.feedFlow    = f.feedFlow ?? 1.0;
    this.tgt.agitator    = f.agitator ?? 1.0;
    this.tgt.tMeasK      = f.tMeasK ?? 320.0;
    this.tgt.tSpK        = f.tSpK ?? 320.0;
    this.tgt.fill        = f.fillTarget ?? 0.82;

    this.timeScale = f.timeScale ?? 1.0;
    this.phase = f.phase ?? '';
    this.stiffness = Boolean(f.stiffness);
    this.hotSpot = typeof f.hotSpot === 'number' ? f.hotSpot : -1;

    if (f.axialConv && f.axialConv.length === 20) {
      this.tgtAxialConv.set(f.axialConv);
    }
    if (f.axialTheta && f.axialTheta.length === 20) {
      this.tgtAxialTheta.set(f.axialTheta);
    }

    const epochVal = typeof f.epoch === 'number' ? f.epoch : null;
    const epochChanged = epochVal !== null && this.lastEpoch !== null && epochVal !== this.lastEpoch;
    if (epochVal !== null) {
      this.lastEpoch = epochVal;
    }

    if (f.snapImmediate === true || epochChanged || this._snapNextFrame) {
      Object.assign(this.cur, this.tgt);
      this.curAxialConv.set(this.tgtAxialConv);
      this.curAxialTheta.set(this.tgtAxialTheta);
      this._snapNextFrame = false;
    }
  }

  dispose() {
    this._disposed = true;
    cancelAnimationFrame(this.animId);
    this.animId = 0;
    if (this.ro) this.ro.disconnect();
    this.abortCtrl.abort();

    this.scene.traverse((obj) => {
      if (obj.geometry) obj.geometry.dispose();
      if (obj.material) {
        if (Array.isArray(obj.material)) {
          obj.material.forEach((m) => m.dispose());
        } else {
          obj.material.dispose();
        }
      }
    });
    if (this.mat) {
      Object.values(this.mat).forEach((m) => {
        if (m && typeof m.dispose === 'function') m.dispose();
      });
    }
    if (this.groundShadowTex) {
      this.groundShadowTex.dispose();
      this.groundShadowTex = null;
    }
    if (this.envRT) this.envRT.dispose();

    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }

  // --- LOOP INTERNO DE ANIMACIÓN Y FÍSICA VISUAL A 60 FPS ---

  _resize() {
    const w = this.container.clientWidth || window.innerWidth || 800;
    const h = this.container.clientHeight || window.innerHeight || 600;
    if (w <= 0 || h <= 0) return;
    this.viewportW = w;
    this.viewportH = h;
    this.aspect = w / h;
    this.camera.aspect = this.aspect;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(w, h, false);
  }

  _updateCurveParticles(flowObj, speed, visible, dt) {
    if (!flowObj) return;
    flowObj.im.visible = visible;
    if (!visible) return;
    const d = this._dummy;
    d.scale.setScalar(1.0);
    d.rotation.set(0, 0, 0);
    for (let i = 0; i < flowObj.count; i++) {
      flowObj.phases[i] = (flowObj.phases[i] + dt * speed) % 1.0;
      flowObj.curve.getPoint(flowObj.phases[i], d.position);
      d.updateMatrix();
      flowObj.im.setMatrixAt(i, d.matrix);
    }
    flowObj.im.instanceMatrix.needsUpdate = true;
  }

  _tick(dt, now) {
    // 1. Suavizado exponencial de magnitudes físicas (5 Hz -> 60 FPS)
    const alpha = 1.0 - Math.exp(-dt / 0.25);
    const c = this.cur, tg = this.tgt;
    c.conversion  += (tg.conversion  - c.conversion) * alpha;
    c.theta       += (tg.theta       - c.theta) * alpha;
    c.thetaJ      += (tg.thetaJ      - c.thetaJ) * alpha;
    c.rateNorm    += (tg.rateNorm    - c.rateNorm) * alpha;
    c.runawayRisk += (tg.runawayRisk - c.runawayRisk) * alpha;
    c.boiling     += (tg.boiling     - c.boiling) * alpha;
    c.coolantFlow += (tg.coolantFlow - c.coolantFlow) * alpha;
    c.feedFlow    += (tg.feedFlow    - c.feedFlow) * alpha;
    c.agitator    += (tg.agitator    - c.agitator) * alpha;
    c.tMeasK      += (tg.tMeasK      - c.tMeasK) * alpha;
    c.tSpK        += (tg.tSpK        - c.tSpK) * alpha;

    const isBatchFlowPhase =
      this.selectedReactor === 'batch' && (this.phase === 'charging' || this.phase === 'draining');
    const fillSpeed = 0.28 * Math.max(this.timeScale, isBatchFlowPhase ? 1.0 : 0.08);
    c.fill += Math.sign(tg.fill - c.fill) * Math.min(Math.abs(tg.fill - c.fill), fillSpeed * dt);

    for (let i = 0; i < 20; i++) {
      this.curAxialConv[i] += (this.tgtAxialConv[i] - this.curAxialConv[i]) * alpha;
      this.curAxialTheta[i] += (this.tgtAxialTheta[i] - this.curAxialTheta[i]) * alpha;
    }

    // 2. Control de orientación 3D y cámara
    if (this.resetRequested) {
      this.targetSpinQuat.copy(this.homeQuat);
      this.resetRequested = false;
    }
    if (Math.abs(this.turnQueue) > 0.001) {
      const step = this.turnQueue * (1.0 - Math.exp(-dt * 5.0));
      this._tmpQuat.setFromAxisAngle(AXIS_Y, step);
      this.targetSpinQuat.premultiply(this._tmpQuat);
      this.turnQueue -= step;
    }
    this.spinQuat.slerp(this.targetSpinQuat, 1.0 - Math.exp(-dt * 12.0));

    const motionScale = this.reducedMotion ? 0.35 : 1.0;
    const idleHover = Math.sin(now * 0.0015) * 0.025 * motionScale;

    const aspect = this.aspect || 1.6;
    const vh = this.viewportH || 600;
    const isPortrait = aspect < 0.85;

    // 3. Posicionamiento según modo Galería vs Operando
    if (this.mode === 'gallery') {
      const narrowGalleryScale =
        aspect < 1.35 ? Math.max(1.0, Math.min(1.62, 1.12 / Math.max(aspect, 0.48))) : 1.0;
      const lowHeightGalleryScale =
        vh < 560 ? Math.min(1.38, 560 / Math.max(vh, 340)) : 1.0;
      const targetCamZ = 8.8 * Math.max(1.0, narrowGalleryScale, lowHeightGalleryScale);
      const targetCamY = isPortrait ? 0.0 : 0.05;
      const galleryY = isPortrait ? 0.20 : -0.05;
      this.camera.position.z += (targetCamZ - this.camera.position.z) * 0.12;
      this.camera.position.y += (targetCamY - this.camera.position.y) * 0.12;

      if (!this.carouselBraked) {
        this.carouselAngle += dt * 0.45 * motionScale;
      } else {
        const twoPi = Math.PI * 2;
        const base =
          this.selectedReactor === 'cstr'
            ? 0
            : this.selectedReactor === 'batch'
            ? twoPi / 3
            : (twoPi * 2) / 3;
        const desired = ((-base % twoPi) + twoPi) % twoPi;
        const cycle = Math.floor(this.carouselAngle / twoPi);
        let target = cycle * twoPi + desired;
        if (target < this.carouselAngle - 0.05) target += twoPi;
        this.carouselAngle += (target - this.carouselAngle) * 0.09;
      }

      const radiusX = Math.min(2.85, Math.max(1.55, 2.35 * aspect));
      const radiusZ = Math.min(1.65, Math.max(1.05, 1.35 * aspect));
      const list = [
        { grp: this.cstrGroup, base: 0 },
        { grp: this.batchGroup, base: (Math.PI * 2) / 3 },
        { grp: this.pfrGroup, base: (Math.PI * 4) / 3 },
      ];
      for (let i = 0; i < list.length; i++) {
        const { grp, base } = list[i];
        grp.visible = true;
        const ang = base + this.carouselAngle;
        const tx = Math.sin(ang) * radiusX;
        const tz = (Math.cos(ang) - 1.0) * radiusZ;
        const isSel = this.carouselBraked && this.selectedReactor === grp.name;
        const sc = isSel ? 0.85 : 0.65;
        this._tmpVec.set(tx, galleryY + idleHover, tz);
        this._tmpScale.set(sc, sc, sc);
        grp.position.lerp(this._tmpVec, 0.12);
        grp.scale.lerp(this._tmpScale, 0.12);
        grp.quaternion.slerp(this.homeQuat, 0.08);
      }
      if (this.groundShadow) this.groundShadow.visible = false;
    } else {
      const narrowOpScale =
        aspect < 1.0 ? Math.min(1.85, 0.98 / Math.max(aspect, 0.45)) : 1.0;
      const lowHeightOpScale =
        vh < 540 ? Math.min(1.45, 540 / Math.max(vh, 320)) : 1.0;
      const wideOpScale =
        aspect > 2.1 ? Math.min(1.35, aspect / 2.1) : 1.0;
      const targetCamZ = 8.8 * Math.max(1.0, narrowOpScale, lowHeightOpScale, wideOpScale);
      this.camera.position.z = targetCamZ;
      this.camera.position.y = 0.0;

      const activeGrp =
        this.selectedReactor === 'cstr'
          ? this.cstrGroup
          : this.selectedReactor === 'batch'
          ? this.batchGroup
          : this.pfrGroup;
      activeGrp.visible = true;
      activeGrp.position.set(0, 0, 0);
      activeGrp.quaternion.copy(this.spinQuat);
      const sc = Math.max(0.55, Math.min(3.4, this.zoomState));
      activeGrp.scale.set(sc, sc, sc);

      if (this.groundShadow) {
        this.groundShadow.visible = true;
        const shadowSc = Math.max(0.7, Math.min(1.8, 0.92 + (sc - 1.0) * 0.42));
        this.groundShadow.scale.set(shadowSc, shadowSc, 1);
      }

      if (this.cstrGroup !== activeGrp) this.cstrGroup.visible = false;
      if (this.batchGroup !== activeGrp) this.batchGroup.visible = false;
      if (this.pfrGroup !== activeGrp) this.pfrGroup.visible = false;

      if (this.cutawayActive) {
        this._tmpVec2.set(0, 1, 0).applyQuaternion(activeGrp.quaternion).normalize();
        this._tmpVec3.set(0, 0, -1);
        const dot = this._tmpVec3.dot(this._tmpVec2);
        this._tmpVec3.addScaledVector(this._tmpVec2, -dot);
        if (this._tmpVec3.lengthSq() < 1e-6) {
          this._tmpVec3.set(0, 0, -1).applyQuaternion(activeGrp.quaternion);
        }
        this._tmpVec3.normalize();
        this.cutPlane.setFromNormalAndCoplanarPoint(this._tmpVec3, activeGrp.position);
      } else {
        this.cutPlane.normal.set(0, 0, -1);
        this.cutPlane.constant = 1000.0;
      }
    }

    // 4. Color físico del líquido reactivo (conversión X_A + nivel térmico θ + pulso runaway)
    const fluidCol = this._tmpCol1.copy(COLOR_REACTANTS).lerp(COLOR_PRODUCT, c.conversion);
    const warmFactor = Math.min(1.0, Math.max(0.0, (c.theta - 0.35) * 1.8));
    fluidCol.lerp(COLOR_HOT, warmFactor * 0.45);

    const pulse = (Math.sin(now * 0.008) * 0.5 + 0.5) * motionScale;
    if (c.runawayRisk > 0.05) {
      fluidCol.lerp(COLOR_RUNAWAY, c.runawayRisk * pulse * 0.65);
    }

    this.mat.liquidCstr.color.copy(fluidCol);
    this.mat.liquidBatch.color.copy(fluidCol);

    // Resaltado visual de todas las piezas interactivas seleccionadas
    const hlVessel = this.highlightedPart === 'vessel' ? 0.38 * pulse : 0.0;
    const hlJacket = this.highlightedPart === 'jacket' ? 0.48 * pulse : 0.0;
    const hlValve  = this.highlightedPart === 'valve'  ? 0.55 * pulse : 0.0;
    const hlThermo = this.highlightedPart === 'thermometer' ? 0.55 * pulse : 0.0;
    const hlAgit   = this.highlightedPart === 'agitator' ? 0.52 * pulse : 0.0;
    const hlFeed   = this.highlightedPart === 'feed' ? 0.45 * pulse : 0.0;

    this.mat.liquidCstr.emissive.copy(c.runawayRisk > 0.2 ? COLOR_RUNAWAY : fluidCol);
    this.mat.liquidCstr.emissiveIntensity = c.rateNorm * 0.22 + c.runawayRisk * 0.45 * pulse + hlVessel;
    this.mat.liquidBatch.emissive.copy(this.mat.liquidCstr.emissive);
    this.mat.liquidBatch.emissiveIntensity = this.mat.liquidCstr.emissiveIntensity;

    // Resaltado de Válvula PID, Agitador y Cañerías
    this.mat.valveBody.emissive.copy(hlValve > 0 ? COLOR_HIGHLIGHT : COLOR_BLACK);
    this.mat.valveBody.emissiveIntensity = hlValve;
    this.mat.valveWheel.emissive.copy(hlValve > 0 ? COLOR_HIGHLIGHT : COLOR_BLACK);
    this.mat.valveWheel.emissiveIntensity = hlValve;

    this.mat.motor.emissive.copy(hlAgit > 0 ? COLOR_HIGHLIGHT : COLOR_BLACK);
    this.mat.motor.emissiveIntensity = hlAgit;
    this.mat.shaft.emissive.copy(hlAgit > 0 ? COLOR_HIGHLIGHT : COLOR_BLACK);
    this.mat.shaft.emissiveIntensity = hlAgit;
    this.mat.blade.emissive.copy(hlAgit > 0 ? COLOR_HIGHLIGHT : COLOR_BLACK);
    this.mat.blade.emissiveIntensity = hlAgit;

    this.mat.pipeSteel.emissive.copy(hlFeed > 0 ? COLOR_HIGHLIGHT : COLOR_BLACK);
    this.mat.pipeSteel.emissiveIntensity = hlFeed;

    this.mat.mercury.emissiveIntensity = 0.45 + hlThermo * 1.4;
    this.mat.spMarker.emissiveIntensity = 0.9 + hlThermo * 1.4;

    // Color y actividad de camisa de refrigeración
    const jacketCol = this._tmpCol2.copy(COLOR_COOLANT).lerp(COLOR_WARM_COOL, c.thetaJ);
    this.mat.jacket.color.copy(jacketCol);
    this.mat.jacket.emissive.copy(COLOR_HIGHLIGHT);
    this.mat.jacket.emissiveIntensity = hlJacket;
    this.mat.coolantParticle.color.copy(jacketCol);
    this.mat.coolantParticle.emissive.copy(jacketCol);

    // 5. Nivel local de líquido, vórtice superficial, agitador, termómetro, válvula y flujos en CSTR/Batch
    const vessels = [this.cstrGroup, this.batchGroup];
    for (let vIdx = 0; vIdx < vessels.length; vIdx++) {
      const grp = vessels[vIdx];
      if (!grp.visible) continue;

      const isBatch = grp.name === 'batch';
      const fillLvl = this.mode === 'gallery' ? (isBatch ? 0.85 : 0.82) : c.fill;
      const agitLvl = this.mode === 'gallery' ? 0.8 : c.agitator;
      const liqGrp = grp.userData.liqGroup;
      if (liqGrp) {
        liqGrp.visible = fillLvl > 0.015;
        if (liqGrp.visible) {
          this._updateLiquidMesh(grp, fillLvl, agitLvl);
        }
      }

      // Rotación del agitador mecánico
      if (grp.userData.agitator) {
        const agEff = (this.mode === 'gallery' ? 0.85 : c.agitator * this.timeScale) * motionScale;
        grp.userData.agitator.rotation.y += dt * 7.5 * agEff;
      }

      // LED de diagnóstico en el motor (Verde = OK, Ámbar = Rigidez, Rojo pulsante = Runaway)
      const ledMat = grp.userData.ledMat;
      if (ledMat) {
        if (c.runawayRisk > 0.45) {
          ledMat.color.copy(COLOR_RUNAWAY);
          ledMat.emissive.copy(COLOR_RUNAWAY);
          ledMat.emissiveIntensity = 1.0 + 1.8 * pulse;
        } else if (this.stiffness) {
          ledMat.color.copy(COLOR_LED_STIFF);
          ledMat.emissive.copy(COLOR_LED_STIFF);
          ledMat.emissiveIntensity = 1.4;
        } else {
          ledMat.color.copy(COLOR_LED_OK);
          ledMat.emissive.copy(COLOR_LED_OK);
          ledMat.emissiveIntensity = 1.2;
        }
      }

      // Halo térmico exterior en caso de Runaway
      if (grp.userData.haloMat) {
        grp.userData.haloMat.opacity = c.runawayRisk > 0.1 ? c.runawayRisk * (0.12 + 0.18 * pulse) : 0.0;
      }

      // Termómetro: columna de mercurio (T_medida) + anillo dorado de consigna (T_sp)
      const normMerc = Math.max(0.05, Math.min(1.2, (c.tMeasK - 290.0) / 70.0));
      const normSp   = Math.max(0.05, Math.min(1.2, (c.tSpK - 290.0) / 70.0));
      const merc = grp.userData.mercury;
      if (merc) {
        merc.scale.set(1, normMerc, 1);
        merc.position.y = -0.42 + (normMerc * 0.85) / 2;
      }
      const spRing = grp.userData.spRing;
      if (spRing) {
        spRing.position.y = -0.42 + normSp * 0.85;
        const scaleThermo = this.highlightedPart === 'thermometer' ? 1.35 : 1.0;
        spRing.scale.setScalar(scaleThermo);
      }

      // Válvula neumática PID: carrera del vástago y rotación del volante proporcional a coolantFlow
      const stem = grp.userData.valveStem;
      if (stem) {
        stem.position.y = 0.08 + c.coolantFlow * 0.13;
      }
      const wheel = grp.userData.valveWheel;
      if (wheel) {
        wheel.position.y = 0.19 + c.coolantFlow * 0.13;
        wheel.rotation.y = c.coolantFlow * Math.PI * 2;
      }

      // Partículas de refrigerante en la camisa
      const jp = grp.userData.jacketParticles;
      if (jp) {
        const d = this._dummy;
        const speedJ = (0.08 + c.coolantFlow * 0.75) * Math.max(this.timeScale, this.mode === 'gallery' ? 1.0 : 0.0) * motionScale;
        d.scale.setScalar(0.85 + 0.35 * c.coolantFlow);
        d.rotation.set(0, 0, 0);
        for (let i = 0; i < jp.data.length; i++) {
          const p = jp.data[i];
          p.u = (p.u + dt * speedJ * 0.45) % 1.0;
          p.ang += dt * speedJ * 2.4;
          d.position.set(
            Math.cos(p.ang) * p.r,
            jp.y0 + p.u * (jp.y1 - jp.y0),
            Math.sin(p.ang) * p.r
          );
          d.updateMatrix();
          jp.im.setMatrixAt(i, d.matrix);
        }
        jp.im.instanceMatrix.needsUpdate = true;
      }

      // Flujo en cañerías de entrada y salida/descarga
      const ts = (this.mode === 'gallery' ? 1.0 : this.timeScale) * motionScale;
      const batchFlowTs = isBatch ? Math.max(ts, motionScale) : ts;
      const inActive = isBatch
        ? (this.mode === 'operating' && this.phase === 'charging' && c.fill < tg.fill - 0.005)
        : (c.feedFlow > 0.02 && ts > 0);
      this._updateCurveParticles(
        grp.userData.inFlow,
        Math.max(0.25, c.feedFlow * 0.55) * batchFlowTs,
        inActive,
        dt
      );

      const outActive = isBatch
        ? (this.mode === 'operating' && this.phase === 'draining' && c.fill > 0.015)
        : (c.feedFlow > 0.02 && ts > 0);
      if (grp.userData.outFlowMat) {
        grp.userData.outFlowMat.color.copy(fluidCol);
        grp.userData.outFlowMat.emissive.copy(fluidCol);
      }
      this._updateCurveParticles(
        grp.userData.outFlow,
        Math.max(0.28, c.feedFlow * 0.55) * batchFlowTs,
        outActive,
        dt
      );

      // Manija de la válvula esférica inferior en Batch (gira 90° al descargar)
      if (grp.userData.drainHandle) {
        const targetRot = this.phase === 'draining' ? Math.PI / 2 : 0.0;
        grp.userData.drainHandle.rotation.z += (targetRot - grp.userData.drainHandle.rotation.z) * 0.15;
      }

      // Burbujas de ebullición y penacho de vapor según c.boiling
      const liqP = grp.userData.liqParams;
      const topLiqY = liqP.yBot + fillLvl * liqP.maxLiqH;
      const bObj = grp.userData.bubbles;
      if (bObj && fillLvl > 0.1) {
        const count = Math.round(bObj.data.length * c.boiling);
        bObj.im.count = count;
        const d = this._dummy;
        const yBubMin = 0.08;
        const maxBubY = Math.max(yBubMin + 0.08, topLiqY - 0.08);
        for (let i = 0; i < count; i++) {
          const b = bObj.data[i];
          const u = (b.ph + now * 0.001 * b.sp * (1.0 + c.agitator) * Math.max(ts, 0.1)) % 1.0;
          const yBub = yBubMin + u * (maxBubY - yBubMin);
          const rLim = Math.max(0.06, vesselInnerRadius(yBub, liqP.R, liqP.hb) - 0.05);
          const rCur = Math.hypot(b.x, b.z);
          const kR = rCur > rLim && rCur > 1e-4 ? rLim / rCur : 1.0;
          d.position.set(b.x * kR, yBub, b.z * kR);
          d.scale.setScalar(0.75 + Math.sin(now * 0.006 + i) * 0.3);
          d.updateMatrix();
          bObj.im.setMatrixAt(i, d.matrix);
        }
        if (count > 0) bObj.im.instanceMatrix.needsUpdate = true;
      } else if (bObj) {
        bObj.im.count = 0;
      }

      const stObj = grp.userData.steam;
      if (stObj) {
        const sCount = Math.round(stObj.data.length * c.boiling);
        stObj.im.count = sCount;
        const d = this._dummy;
        for (let i = 0; i < sCount; i++) {
          const sp = stObj.data[i];
          const u = (sp.ph + now * 0.0008 * Math.max(ts, 0.1)) % 1.0;
          d.position.set(stObj.x0 + sp.dx * u * 2.2, stObj.y0 + u * 0.75, sp.dz * u * 2.2);
          d.scale.setScalar(0.5 + u * 1.4);
          d.updateMatrix();
          stObj.im.setMatrixAt(i, d.matrix);
        }
        if (sCount > 0) stObj.im.instanceMatrix.needsUpdate = true;
      }

      // Trazadores químicos (A + B -> P)
      const trObj = grp.userData.tracers;
      if (trObj) {
        const showTracers = fillLvl > 0.08 && (this.cutawayActive || this.highlightedPart === 'vessel');
        trObj.im.visible = showTracers;
        if (showTracers) {
          const im = trObj.im;
          const count = trObj.data.length;
          const agit = c.agitator * ts;
          const conv = c.conversion;
          const d = this._dummy;
          const omega = (agit > 0.05 ? agit * 6.2 : 0.15) * (1.0 + 0.5 * c.rateNorm);
          const yMin = 0.08;
          const maxY = Math.max(yMin + 0.06, topLiqY - 0.06);

          for (let i = 0; i < count; i++) {
            const p = trObj.data[i];
            p.ang += omega * dt * (0.8 / Math.max(p.r, 0.2));
            const circV = (p.r < 0.45 ? -0.65 : 0.5) * Math.max(agit, 0.1);
            p.y += circV * dt + p.vY * dt * 0.1;

            if (p.y > maxY) {
              p.y = maxY - 0.03;
              p.r = 0.12 + Math.random() * 0.28;
            } else if (p.y < yMin) {
              p.y = yMin + 0.03;
              p.r = 0.46 + Math.random() * 0.36;
            }

            p.y = Math.max(yMin, Math.min(maxY, p.y));
            const rLim = Math.max(0.08, vesselInnerRadius(p.y, liqP.R, liqP.hb) - 0.05);
            const rSafe = Math.min(p.r, rLim);

            d.position.set(Math.cos(p.ang) * rSafe, p.y, Math.sin(p.ang) * rSafe);
            d.scale.setScalar(0.9 + Math.sin(now * 0.004 + i) * 0.2);
            d.updateMatrix();
            im.setMatrixAt(i, d.matrix);

            const isReacted = i / count < conv;
            const col = isReacted ? COLOR_PRODUCT : p.species === 'A' ? COLOR_SPECIES_A : COLOR_SPECIES_B;
            im.setColorAt(i, col);
          }
          im.instanceMatrix.needsUpdate = true;
          if (im.instanceColor) im.instanceColor.needsUpdate = true;
        }
      }
    }

    // 6. Haz tubular PFR (19 tubos × 20 celdas axiales + flujo pistón + contracorriente + Hot-Spot)
    if (this.pfrGroup.visible) {
      const pfr = this.pfrGroup;
      const tubeIm = pfr.userData.tubeIm;
      const count = pfr.userData.tubeCount || 19;
      const tmpCol = this._tmpCol3;
      const ts = (this.mode === 'gallery' ? 1.0 : this.timeScale) * motionScale;

      if (pfr.userData.tubeMat) {
        pfr.userData.tubeMat.emissive.copy(COLOR_HIGHLIGHT);
        pfr.userData.tubeMat.emissiveIntensity = this.highlightedPart === 'tubes' ? 0.32 * pulse : 0.0;
      }

      let idx = 0;
      for (let s = 0; s < 20; s++) {
        const segConv = this.curAxialConv[s];
        const segTheta = this.curAxialTheta[s];

        tmpCol.copy(COLOR_REACTANTS).lerp(COLOR_PRODUCT, segConv);
        if (segTheta > 0.38) {
          tmpCol.lerp(COLOR_HOT, Math.min(1.0, (segTheta - 0.38) * 1.4));
        }

        for (let t = 0; t < count; t++) {
          tubeIm.setColorAt(idx, tmpCol);
          idx++;
        }
      }
      if (tubeIm.instanceColor) tubeIm.instanceColor.needsUpdate = true;

      // Partículas de flujo pistón descendiendo por los 19 tubos (z=0 arriba -> z=L abajo)
      const plug = pfr.userData.plugParticles;
      if (plug) {
        const d = this._dummy;
        const speedP = Math.max(0.12, c.feedFlow * 0.35) * ts;
        d.scale.setScalar(1.0);
        d.rotation.set(0, 0, 0);
        for (let i = 0; i < plug.phases.length; i++) {
          plug.phases[i] = (plug.phases[i] + dt * speedP) % 1.0;
          const frac = plug.phases[i]; // 0 = entrada superior, 1 = salida inferior
          const [tx, tz] = plug.coords[i % plug.coords.length];
          const yPos = plug.yTop - frac * (plug.yTop - plug.yBot);
          d.position.set(tx, yPos, tz);
          d.updateMatrix();
          plug.im.setMatrixAt(i, d.matrix);

          const cellIdx = Math.min(19, Math.floor(frac * 20));
          tmpCol.copy(COLOR_REACTANTS).lerp(COLOR_PRODUCT, this.curAxialConv[cellIdx]);
          plug.im.setColorAt(i, tmpCol);
        }
        plug.im.instanceMatrix.needsUpdate = true;
        if (plug.im.instanceColor) plug.im.instanceColor.needsUpdate = true;
      }

      // Partículas de refrigerante en contracorriente (suben por la carcasa)
      const sc = pfr.userData.shellCoolant;
      if (sc) {
        const d = this._dummy;
        const speedC = (0.08 + c.coolantFlow * 0.65) * ts;
        d.scale.setScalar(0.85 + 0.35 * c.coolantFlow);
        d.rotation.set(0, 0, 0);
        for (let i = 0; i < sc.data.length; i++) {
          const p = sc.data[i];
          p.u = (p.u + dt * speedC * 0.45) % 1.0;
          const yPos = sc.y0 + p.u * (sc.y1 - sc.y0);
          const sway = Math.sin(p.u * Math.PI * 4 + i) * 0.08;
          d.position.set(p.x + sway, yPos, p.z);
          d.updateMatrix();
          sc.im.setMatrixAt(i, d.matrix);
        }
        sc.im.instanceMatrix.needsUpdate = true;
      }

      // Cañerías de entrada superior y salida inferior del PFR
      this._updateCurveParticles(pfr.userData.inFlow, Math.max(0.25, c.feedFlow * 0.55) * ts, c.feedFlow > 0.02 && ts > 0, dt);
      if (pfr.userData.outFlowMat) {
        tmpCol.copy(COLOR_REACTANTS).lerp(COLOR_PRODUCT, this.curAxialConv[19]);
        pfr.userData.outFlowMat.color.copy(tmpCol);
        pfr.userData.outFlowMat.emissive.copy(tmpCol);
      }
      this._updateCurveParticles(pfr.userData.outFlow, Math.max(0.25, c.feedFlow * 0.55) * ts, c.feedFlow > 0.02 && ts > 0, dt);

      // Válvula y termómetro del PFR
      if (pfr.userData.valveStem) pfr.userData.valveStem.position.y = 0.08 + c.coolantFlow * 0.12;
      if (pfr.userData.valveWheel) {
        pfr.userData.valveWheel.position.y = 0.18 + c.coolantFlow * 0.12;
        pfr.userData.valveWheel.rotation.y = c.coolantFlow * Math.PI * 2;
      }
      const merc = pfr.userData.mercury;
      if (merc) {
        const normMerc = Math.max(0.05, Math.min(1.2, (c.tMeasK - 290.0) / 70.0));
        merc.scale.set(1, normMerc, 1);
        merc.position.y = -0.38 + (normMerc * 0.80) / 2;
      }
      const spRing = pfr.userData.spRing;
      if (spRing) {
        const normSp = Math.max(0.05, Math.min(1.2, (c.tSpK - 290.0) / 70.0));
        spRing.position.y = -0.38 + normSp * 0.80;
        const scaleThermo = this.highlightedPart === 'thermometer' ? 1.35 : 1.0;
        spRing.scale.setScalar(scaleThermo);
      }

      // Toroide indicador de Hot-Spot en la celda axial crítica (orientado de arriba s=0 a abajo s=19)
      const hsMesh = pfr.userData.hotSpotMesh;
      if (hsMesh) {
        if (this.hotSpot >= 0 && this.hotSpot < 20) {
          hsMesh.visible = true;
          const segH = (2.8 * 0.88) / 20.0;
          hsMesh.position.y = 0.16 + (19 - this.hotSpot + 0.5) * segH;
          const hsBoost = this.highlightedPart === 'hotspot' ? 0.25 : 0.0;
          const hsPulse = Math.sin(now * 0.009) * 0.18 * motionScale + 1.0 + hsBoost;
          hsMesh.scale.set(hsPulse, hsPulse, hsPulse);
        } else {
          hsMesh.visible = false;
        }
      }
    }

    this.renderer.render(this.scene, this.camera);
  }
}
