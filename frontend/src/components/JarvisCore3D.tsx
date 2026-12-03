import React, { useEffect, useRef } from "react";
import * as THREE from "three";
import { OrbStyle } from "../types";
import {
  attachWebGLContextGuards,
  createSafeWebGLRenderer,
  disposeWebGLResources,
} from "../utils/webglSafe";

interface JarvisCore3DProps {
  mood: string; // CALM | HAPPY | PLAYFUL | CURIOUS | FOCUSED | ALERT | SOLEMN | CALIBRATING
  speaking: boolean;
  listening: boolean;
  variant?: OrbStyle;
  audioLevelRef: React.MutableRefObject<number>;
  audioFreqRef: React.MutableRefObject<Uint8Array | null>;
  showReflection?: boolean;
}

const MOOD_PALETTES: Record<string, { primary: number; rim: number; pace: number }> = {
  CALM: { primary: 0x14b8a6, rim: 0x5eead4, pace: 1.0 },
  NOMINAL: { primary: 0x14b8a6, rim: 0x5eead4, pace: 1.0 },
  HAPPY: { primary: 0x10b981, rim: 0x6ee7b7, pace: 1.25 },
  PLAYFUL: { primary: 0x8b5cf6, rim: 0xd8b4fe, pace: 1.38 },
  HUMOR: { primary: 0x8b5cf6, rim: 0xd8b4fe, pace: 1.38 },
  CURIOUS: { primary: 0x2563eb, rim: 0x7dd3fc, pace: 1.15 },
  FOCUSED: { primary: 0xd97706, rim: 0xfcd34d, pace: 1.08 },
  CAUTION: { primary: 0xd97706, rim: 0xfcd34d, pace: 1.08 },
  ALERT: { primary: 0xdc2626, rim: 0xfca5a5, pace: 1.55 },
  COMBAT: { primary: 0xdc2626, rim: 0xfca5a5, pace: 1.55 },
  SOLEMN: { primary: 0x4f46e5, rim: 0xa5b4fc, pace: 0.72 },
  CALIBRATING: { primary: 0x0ea5e9, rim: 0x67e8f9, pace: 2.2 },
};

const NOISE_GLSL = /* glsl */ `
float softTanh(float x) {
  float cx = clamp(x, -4.0, 4.0);
  float e2x = exp(2.0 * cx);
  return (e2x - 1.0) / (e2x + 1.0);
}

vec4 permute(vec4 x){return mod(((x*34.0)+1.0)*x, 289.0);}
vec4 taylorInvSqrt(vec4 r){return 1.79284291400159 - 0.85373472095314 * r;}

float snoise(vec3 v){
  const vec2  C = vec2(1.0/6.0, 1.0/3.0);
  const vec4  D = vec4(0.0, 0.5, 1.0, 2.0);
  vec3 i  = floor(v + dot(v, C.yyy));
  vec3 x0 = v - i + dot(i, C.xxx);
  vec3 g = step(x0.yzx, x0.xyz);
  vec3 l = 1.0 - g;
  vec3 i1 = min(g.xyz, l.zxy);
  vec3 i2 = max(g.xyz, l.zxy);
  vec3 x1 = x0 - i1 + C.xxx;
  vec3 x2 = x0 - i2 + C.yyy;
  vec3 x3 = x0 - D.yyy;
  i = mod(i, 289.0);
  vec4 p = permute(permute(permute(
             i.z + vec4(0.0, i1.z, i2.z, 1.0))
           + i.y + vec4(0.0, i1.y, i2.y, 1.0))
           + i.x + vec4(0.0, i1.x, i2.x, 1.0));
  float n_ = 1.0/7.0;
  vec3  ns = n_ * D.wyz - D.xzx;
  vec4 j = p - 49.0 * floor(p * ns.z * ns.z);
  vec4 x_ = floor(j * ns.z);
  vec4 y_ = floor(j - 7.0 * x_);
  vec4 x = x_ *ns.x + ns.yyyy;
  vec4 y = y_ *ns.x + ns.yyyy;
  vec4 h = 1.0 - abs(x) - abs(y);
  vec4 b0 = vec4(x.xy, y.xy);
  vec4 b1 = vec4(x.zw, y.zw);
  vec4 s0 = floor(b0)*2.0 + 1.0;
  vec4 s1 = floor(b1)*2.0 + 1.0;
  vec4 sh = -step(h, vec4(0.0));
  vec4 a0 = b0.xzyw + s0.xzyw*sh.xxyy;
  vec4 a1 = b1.xzyw + s1.xzyw*sh.zzww;
  vec3 p0 = vec3(a0.xy,h.x);
  vec3 p1 = vec3(a0.zw,h.y);
  vec3 p2 = vec3(a1.xy,h.z);
  vec3 p3 = vec3(a1.zw,h.w);
  vec4 norm = taylorInvSqrt(vec4(dot(p0,p0), dot(p1,p1), dot(p2,p2), dot(p3,p3)));
  p0 *= norm.x; p1 *= norm.y; p2 *= norm.z; p3 *= norm.w;
  vec4 m = max(0.6 - vec4(dot(x0,x0), dot(x1,x1), dot(x2,x2), dot(x3,x3)), 0.0);
  m = m * m;
  return 42.0 * dot(m*m, vec4(dot(p0,x0), dot(p1,x1), dot(p2,x2), dot(p3,x3)));
}

float computeOrbDisplacement(
  vec3 dir,
  float uTime,
  float uVoiceAmp,
  float uBass,
  float uMid,
  float uTreble,
  vec3 uSpikeDir1,
  vec3 uSpikeDir2,
  float uLayerOffset
) {
  float bubble1 = snoise(dir * 2.05 + vec3(uTime * 0.38 + uLayerOffset, -uTime * 0.31, uTime * 0.25));
  float bubble2 = snoise(dir * 4.1 - vec3(uTime * 0.58, uTime * 0.46 + uLayerOffset, -uTime * 0.37));
  float idleWave = bubble1 * 0.085 + bubble2 * 0.032;

  float angleWave = sin(atan(dir.y, dir.x) * 8.0 + uTime * 9.5 + uLayerOffset * 2.0) *
                    cos(dir.z * 5.5 - uTime * 6.8);
  float rimVibration = angleWave * (0.012 + uMid * 0.065 + uTreble * 0.045);

  float focus1 = pow(max(0.0, dot(dir, normalize(uSpikeDir1))), 4.2);
  float focus2 = pow(max(0.0, dot(dir, normalize(uSpikeDir2))), 5.0);
  float fineRipple = 0.68 + 0.32 * snoise(dir * 6.8 + vec3(uTime * 3.4));
  float localizedSpike = (focus1 * (0.28 * uVoiceAmp + 0.12 * uBass) +
                          focus2 * (0.20 * uVoiceAmp + 0.10 * uTreble)) * fineRipple;

  float raw = idleWave * (1.0 + uVoiceAmp * 0.52) + rimVibration + localizedSpike;
  // Soft-knee saturation ensures loud yelling NEVER hits camera/canvas frustum bounds!
  return 0.44 * softTanh(raw * 2.15);
}
`;

const MEMBRANE_VERT = /* glsl */ `
uniform float uTime;
uniform float uVoiceAmp;
uniform float uBass;
uniform float uMid;
uniform float uTreble;
uniform vec3 uSpikeDir1;
uniform vec3 uSpikeDir2;
uniform float uLayerOffset;
uniform float uDispScale;

varying vec3 vNormalView;
varying vec3 vViewPos;
varying float vDisp;
varying vec3 vLocalDir;

${NOISE_GLSL}

void main() {
  vec3 dir = normalize(position);
  float disp = computeOrbDisplacement(
    dir, uTime, uVoiceAmp, uBass, uMid, uTreble, uSpikeDir1, uSpikeDir2, uLayerOffset
  ) * uDispScale;

  vec3 up = abs(dir.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
  vec3 t1 = normalize(cross(up, dir));
  vec3 t2 = cross(dir, t1);
  float eps = 0.05;
  vec3 d1 = normalize(dir + t1 * eps);
  vec3 d2 = normalize(dir + t2 * eps);
  float disp1 = computeOrbDisplacement(d1, uTime, uVoiceAmp, uBass, uMid, uTreble, uSpikeDir1, uSpikeDir2, uLayerOffset) * uDispScale;
  float disp2 = computeOrbDisplacement(d2, uTime, uVoiceAmp, uBass, uMid, uTreble, uSpikeDir1, uSpikeDir2, uLayerOffset) * uDispScale;

  vec3 p0 = dir * (length(position) + disp);
  vec3 p1 = d1 * (length(position) + disp1);
  vec3 p2 = d2 * (length(position) + disp2);
  vec3 perturbedNormal = normalize(cross(p1 - p0, p2 - p0));
  if (dot(perturbedNormal, dir) < 0.0) perturbedNormal = -perturbedNormal;

  vDisp = disp;
  vLocalDir = dir;
  vNormalView = normalize(normalMatrix * perturbedNormal);
  vec4 mvPos = modelViewMatrix * vec4(p0, 1.0);
  vViewPos = -mvPos.xyz;
  gl_Position = projectionMatrix * mvPos;
}
`;

const MEMBRANE_FRAG = /* glsl */ `
uniform vec3 uPrimaryColor;
uniform vec3 uRimColor;
uniform float uOpacity;
uniform float uRimPower;
uniform float uTime;
uniform float uVoiceAmp;

varying vec3 vNormalView;
varying vec3 vViewPos;
varying float vDisp;
varying vec3 vLocalDir;

float hash31(vec3 p) {
  p = fract(p * 0.1031);
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}

void main() {
  if (uOpacity <= 0.005) discard;
  vec3 V = normalize(vViewPos);
  vec3 N = normalize(vNormalView);
  float ndotv = abs(dot(N, V));

  // Softened outer dissolution: fades smoothly instead of forming a harsh razor edge
  float edgeFade = smoothstep(0.0, 0.22, ndotv);
  float fresnel = pow(1.0 - ndotv, uRimPower) * mix(0.55, 1.0, edgeFade);
  float innerMist = pow(1.0 - ndotv, 1.35) * 0.18;

  float grain = hash31(floor(vLocalDir * 78.0 + vec3(floor(uTime * 3.5) * 0.13)));
  float stipple = mix(0.72, 1.24, grain);

  float spikeGlow = smoothstep(0.03, 0.22, vDisp) * (0.42 + uVoiceAmp * 0.65);

  vec3 col = mix(uPrimaryColor, uRimColor, clamp(fresnel * 1.1 + spikeGlow, 0.0, 1.0));
  float alpha = clamp((fresnel * 0.88 + innerMist + spikeGlow * 0.30) * stipple * uOpacity, 0.0, 0.92);
  gl_FragColor = vec4(col * (0.98 + spikeGlow * 0.5), alpha);
}
`;

/**
 * Unified Dissolved Atomic / Nebula / TARS Particle Cloud Shader (5,600 soft gaussian motes)
 * uVariantMode: 0.0 = dissolved_atoms, 1.0 = classic_aether, 2.0 = quantum_nebula, 3.0 = tars_lattice
 */
const ATOMIC_CLOUD_VERT = /* glsl */ `
attribute vec3 aSeed; // x: phase 0..1, y: radial shell 0..1, z: size/drift factor 0..1

uniform float uTime;
uniform float uVoiceAmp;
uniform float uBass;
uniform float uMid;
uniform float uTreble;
uniform vec3 uSpikeDir1;
uniform vec3 uSpikeDir2;
uniform float uVariantMode;

varying float vGlow;
varying float vShell;
varying float vMistMode;

${NOISE_GLSL}

void main() {
  vec3 baseDir = normalize(position);
  float baseR = length(position);
  float phase = aSeed.x * 6.2831853;
  float shell = aSeed.y;

  vec3 pos = position;

  if (uVariantMode < 0.5) {
    // 0: DISSOLVED ATOMS — swirling sub-atomic cloud with vocal wave dispersion & soft outer evaporation
    vec3 tangent1 = normalize(cross(baseDir, vec3(0.17, 0.93, -0.31)));
    vec3 tangent2 = cross(baseDir, tangent1);
    float n1 = snoise(baseDir * 2.6 + vec3(uTime * 0.36 + aSeed.x * 3.0, -uTime * 0.29, uTime * 0.22));
    float n2 = snoise(baseDir * 4.8 - vec3(uTime * 0.52, uTime * 0.41, aSeed.y * 4.0));
    float disp = computeOrbDisplacement(baseDir, uTime, uVoiceAmp, uBass, uMid, uTreble, uSpikeDir1, uSpikeDir2, shell * 1.6);
    // Outer atoms dissolve/evaporate softly outward when speaking, softly bounded by softTanh
    float atomScatter = shell * shell * (0.14 + 0.28 * softTanh(uVoiceAmp * 1.45)) * (0.5 + 0.5 * sin(uTime * 5.2 + phase));
    float r = baseR + disp * (0.65 + 0.45 * shell) + atomScatter;
    vec3 drift = (tangent1 * n1 + tangent2 * n2) * (0.09 + 0.08 * shell + 0.09 * uMid);
    pos = baseDir * r + drift;
  } else if (uVariantMode < 1.5) {
    // 1: CLASSIC AETHER — tighter bioluminescent rim crust hugging the softened membrane
    float disp = computeOrbDisplacement(baseDir, uTime, uVoiceAmp, uBass, uMid, uTreble, uSpikeDir1, uSpikeDir2, 0.0);
    float r = mix(1.34, 1.41, shell) + disp;
    pos = baseDir * r;
  } else if (uVariantMode < 2.5) {
    // 2: QUANTUM NEBULA — swirling spiral-arm stardust mist with billowing volumetric clouds
    float swirl = uTime * (0.28 + 0.35 * (1.0 - shell)) + shell * 2.4;
    float cs = cos(swirl * 0.35);
    float sn = sin(swirl * 0.35);
    vec3 spun = vec3(baseDir.x * cs - baseDir.z * sn, baseDir.y * (0.78 + 0.22 * sin(phase + uTime * 0.6)), baseDir.x * sn + baseDir.z * cs);
    spun = normalize(spun);
    float billow = snoise(spun * 2.2 + vec3(uTime * 0.26, -uTime * 0.22, aSeed.x * 2.0));
    float r = mix(0.28, 1.52, pow(shell, 0.82)) + 0.30 * softTanh((billow * 0.45 + uVoiceAmp * 0.55 + uBass * 0.25));
    pos = spun * r;
  } else {
    // 3: TARS HARMONIC LATTICE — geometric quantized node matrix that scatters into harmonic atoms on voice
    vec3 qDir = normalize(floor(baseDir * 6.5 + 0.5) / 6.5);
    vec3 blendedDir = normalize(mix(qDir, baseDir, clamp(uVoiceAmp * 0.85, 0.08, 0.92)));
    float harmonic = sin(blendedDir.x * 10.0 + uTime * 4.0) * cos(blendedDir.y * 10.0 - uTime * 3.5);
    float ringSnap = mix(0.62, 1.36, floor(shell * 4.0) / 3.0);
    float r = ringSnap + 0.32 * softTanh(harmonic * (0.14 + uMid * 0.38) + uVoiceAmp * 0.42 * aSeed.z);
    pos = blendedDir * r;
  }

  vec4 mvPos = modelViewMatrix * vec4(pos, 1.0);
  vec3 viewDir = normalize(-mvPos.xyz);
  vec3 normView = normalize(normalMatrix * normalize(pos));
  float rim = pow(1.0 - abs(dot(normView, viewDir)), 1.55);

  vShell = shell;
  vMistMode = (uVariantMode > 1.5 && uVariantMode < 2.5) ? 1.0 : 0.0;
  vGlow = clamp(0.28 + rim * 0.62 + uVoiceAmp * 0.38 + (1.0 - shell) * 0.22, 0.0, 1.35);

  float basePt = (vMistMode > 0.5)
    ? (3.2 + aSeed.z * 5.8 + uVoiceAmp * 2.4)
    : (1.6 + aSeed.z * 2.8 + rim * 2.1 + uVoiceAmp * 1.9);
  gl_PointSize = basePt * (4.4 / max(1.2, -mvPos.z));
  gl_Position = projectionMatrix * mvPos;
}
`;

const ATOMIC_CLOUD_FRAG = /* glsl */ `
uniform vec3 uPrimaryColor;
uniform vec3 uRimColor;
uniform float uCloudOpacity;

varying float vGlow;
varying float vShell;
varying float vMistMode;

void main() {
  vec2 uv = gl_PointCoord - vec2(0.5);
  float d = length(uv);
  if (d > 0.5) discard;

  // Silky gaussian atomic falloff — completely dissolves hard particle edges!
  float falloff = (vMistMode > 0.5)
    ? exp(-d * d * 9.0) * smoothstep(0.5, 0.08, d) * 0.52
    : exp(-d * d * 13.5) * smoothstep(0.5, 0.04, d);

  vec3 col = mix(uPrimaryColor, uRimColor, clamp(vShell * 0.72 + vGlow * 0.36, 0.0, 1.0));
  // Outer shell atoms gently fade so the perimeter breathes like vapor into space
  float outerFeather = mix(1.0, 0.48, smoothstep(0.75, 1.0, vShell));
  float alpha = falloff * vGlow * outerFeather * uCloudOpacity;
  gl_FragColor = vec4(col * (1.05 + vGlow * 0.32), clamp(alpha, 0.0, 0.88));
}
`;

/**
 * Soft Dissolved Atomic & Multi-Variant 3D Acoustic Orb + Mirrored Obsidian Floor Reflection.
 * Variants:
 *  - 'dissolved_atoms' (default): Soft dissolved sub-atomic cloud + whisper mist core
 *  - 'classic_aether': Softened double-membrane Aether ribbon orb + scallop ring
 *  - 'quantum_nebula': Pure swirling stardust mist & volumetric nebula filaments
 *  - 'tars_lattice': Geometric quantized TARS resonance matrix + counter-rotating rings
 */
export const JarvisCore3D: React.FC<JarvisCore3DProps> = ({
  mood,
  speaking,
  listening,
  variant = "dissolved_atoms",
  audioLevelRef,
  audioFreqRef,
  showReflection = false,
}) => {
  const mountRef = useRef<HTMLDivElement | null>(null);
  const reflectCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const stateRef = useRef({ mood, speaking, listening, variant });

  useEffect(() => {
    stateRef.current = { mood, speaking, listening, variant };
  }, [mood, speaking, listening, variant]);

  useEffect(() => {
    const container = mountRef.current;
    if (!container) return;

    const width = container.clientWidth || 520;
    const height = container.clientHeight || 500;

    const scene = new THREE.Scene();
    // Pulled camera back to z=5.65 (frustum half-height = 2.17 units >> max 1.78 orb reach -> ZERO clipping!)
    const camera = new THREE.PerspectiveCamera(42, width / height, 0.1, 100);
    camera.position.set(0, 0, 5.65);

    const renderer = createSafeWebGLRenderer({
      antialias: true,
      alpha: true,
      preserveDrawingBuffer: showReflection,
    });
    if (!renderer) {
      return;
    }
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    container.innerHTML = "";
    container.appendChild(renderer.domElement);

    let contextLost = false;
    const detachContextGuards = attachWebGLContextGuards(
      renderer.domElement,
      () => {
        contextLost = true;
      },
      () => {
        contextLost = false;
      }
    );

    const root = new THREE.Group();
    scene.add(root);

    const primaryColor = new THREE.Color(0x14b8a6);
    const rimColor = new THREE.Color(0x5eead4);
    const targetPrimary = new THREE.Color(0x14b8a6);
    const targetRim = new THREE.Color(0x5eead4);

    const makeMembraneUniforms = (layerOffset: number, opacity: number, rimPower: number, dispScale: number) => ({
      uTime: { value: 0 },
      uVoiceAmp: { value: 0 },
      uBass: { value: 0 },
      uMid: { value: 0 },
      uTreble: { value: 0 },
      uSpikeDir1: { value: new THREE.Vector3(0.85, 0.4, 0.25).normalize() },
      uSpikeDir2: { value: new THREE.Vector3(-0.7, -0.55, 0.35).normalize() },
      uLayerOffset: { value: layerOffset },
      uDispScale: { value: dispScale },
      uPrimaryColor: { value: primaryColor.clone() },
      uRimColor: { value: rimColor.clone() },
      uOpacity: { value: opacity },
      uRimPower: { value: rimPower },
    });

    const outerUniforms = makeMembraneUniforms(0.0, 0.24, 1.85, 0.92);
    const outerShell = new THREE.Mesh(
      new THREE.IcosahedronGeometry(1.34, 6),
      new THREE.ShaderMaterial({
        uniforms: outerUniforms,
        vertexShader: MEMBRANE_VERT,
        fragmentShader: MEMBRANE_FRAG,
        transparent: true,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
        side: THREE.DoubleSide,
      })
    );
    root.add(outerShell);

    const innerMemUniforms = makeMembraneUniforms(2.4, 0.20, 2.05, 0.78);
    const innerMemShell = new THREE.Mesh(
      new THREE.IcosahedronGeometry(1.14, 5),
      new THREE.ShaderMaterial({
        uniforms: innerMemUniforms,
        vertexShader: MEMBRANE_VERT,
        fragmentShader: MEMBRANE_FRAG,
        transparent: true,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
        side: THREE.DoubleSide,
      })
    );
    root.add(innerMemShell);

    // 5,600 Dissolved Sub-Atomic / Stardust / Lattice Particles
    const atomCount = 5600;
    const atomPositions = new Float32Array(atomCount * 3);
    const atomSeeds = new Float32Array(atomCount * 3);
    for (let i = 0; i < atomCount; i++) {
      const phi = Math.acos(1 - (2 * (i + 0.5)) / atomCount);
      const theta = Math.PI * (1 + Math.sqrt(5)) * i;
      const shell = Math.pow(Math.random(), 0.62); // denser toward outer atomic aura, rich inner core
      const r = 0.38 + shell * 1.04;
      atomPositions[i * 3] = r * Math.sin(phi) * Math.cos(theta);
      atomPositions[i * 3 + 1] = r * Math.cos(phi);
      atomPositions[i * 3 + 2] = r * Math.sin(phi) * Math.sin(theta);

      atomSeeds[i * 3] = Math.random();
      atomSeeds[i * 3 + 1] = shell;
      atomSeeds[i * 3 + 2] = Math.random();
    }
    const atomGeo = new THREE.BufferGeometry();
    atomGeo.setAttribute("position", new THREE.BufferAttribute(atomPositions, 3));
    atomGeo.setAttribute("aSeed", new THREE.BufferAttribute(atomSeeds, 3));

    const atomUniforms = {
      uTime: { value: 0 },
      uVoiceAmp: { value: 0 },
      uBass: { value: 0 },
      uMid: { value: 0 },
      uTreble: { value: 0 },
      uSpikeDir1: { value: new THREE.Vector3(0.85, 0.4, 0.25).normalize() },
      uSpikeDir2: { value: new THREE.Vector3(-0.7, -0.55, 0.35).normalize() },
      uPrimaryColor: { value: primaryColor.clone() },
      uRimColor: { value: rimColor.clone() },
      uVariantMode: { value: 0.0 },
      uCloudOpacity: { value: 0.86 },
    };

    const atomicCloud = new THREE.Points(
      atomGeo,
      new THREE.ShaderMaterial({
        uniforms: atomUniforms,
        vertexShader: ATOMIC_CLOUD_VERT,
        fragmentShader: ATOMIC_CLOUD_FRAG,
        transparent: true,
        depthWrite: false,
        blending: THREE.AdditiveBlending,
      })
    );
    root.add(atomicCloud);

    // Subtle inner harmonic scallop & gyroscope rings (weighted per variant)
    const scallopSegments = 180;
    const scallopPts = new Float32Array((scallopSegments + 1) * 3);
    const scallopGeo = new THREE.BufferGeometry();
    scallopGeo.setAttribute("position", new THREE.BufferAttribute(scallopPts, 3));
    const scallopMat = new THREE.LineBasicMaterial({
      color: 0x2dd4bf,
      transparent: true,
      opacity: 0.16,
      blending: THREE.AdditiveBlending,
    });
    const scallopLoop = new THREE.LineLoop(scallopGeo, scallopMat);
    root.add(scallopLoop);

    const tarsRingsGroup = new THREE.Group();
    const ringMat1 = new THREE.MeshBasicMaterial({
      color: 0x5eead4,
      transparent: true,
      opacity: 0.0,
      side: THREE.DoubleSide,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    const ring1 = new THREE.Mesh(new THREE.RingGeometry(0.96, 0.974, 96), ringMat1);
    const ring2 = new THREE.Mesh(new THREE.RingGeometry(1.18, 1.192, 96), ringMat1);
    ring2.rotation.x = Math.PI / 3;
    tarsRingsGroup.add(ring1, ring2);
    root.add(tarsRingsGroup);

    const coreGroup = new THREE.Group();
    root.add(coreGroup);

    const coreDotPositions: number[] = [];
    const latRings = 11;
    const coreRadius = 0.46;
    for (let li = 1; li < latRings; li++) {
      const phi = (li / latRings) * Math.PI;
      const ringR = Math.sin(phi) * coreRadius;
      const y = Math.cos(phi) * coreRadius;
      const dotsInRing = Math.max(8, Math.round(28 * Math.sin(phi)));
      for (let di = 0; di < dotsInRing; di++) {
        const th = (di / dotsInRing) * Math.PI * 2;
        coreDotPositions.push(ringR * Math.cos(th), y, ringR * Math.sin(th));
      }
    }
    const coreDotsGeo = new THREE.BufferGeometry();
    coreDotsGeo.setAttribute("position", new THREE.Float32BufferAttribute(coreDotPositions, 3));
    const coreDotsMat = new THREE.PointsMaterial({
      color: 0x5eead4,
      size: 0.032,
      transparent: true,
      opacity: 0.62,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    coreGroup.add(new THREE.Points(coreDotsGeo, coreDotsMat));

    // Soft outer evaporated mist halo (ambient drifting quantum dust)
    const ambCount = 160;
    const ambPos = new Float32Array(ambCount * 3);
    for (let i = 0; i < ambCount; i++) {
      const r = 1.38 + Math.random() * 0.48;
      const th = Math.random() * Math.PI * 2;
      const ph = Math.acos(2 * Math.random() - 1);
      ambPos[i * 3] = r * Math.sin(ph) * Math.cos(th);
      ambPos[i * 3 + 1] = r * Math.sin(ph) * Math.sin(th);
      ambPos[i * 3 + 2] = r * Math.cos(ph);
    }
    const ambGeo = new THREE.BufferGeometry();
    ambGeo.setAttribute("position", new THREE.BufferAttribute(ambPos, 3));
    const ambMat = new THREE.PointsMaterial({
      color: 0x5eead4,
      size: 0.022,
      transparent: true,
      opacity: 0.34,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    });
    const ambientSparks = new THREE.Points(ambGeo, ambMat);
    root.add(ambientSparks);

    let smoothAmp = 0;
    let smoothBass = 0;
    let smoothMid = 0;
    let smoothTreble = 0;
    let spikeAngle1 = 0.7;
    let spikeAngle2 = 3.8;
    const spikeDir1 = new THREE.Vector3(1, 0, 0);
    const spikeDir2 = new THREE.Vector3(-1, 0, 0);

    const clock = new THREE.Clock();
    let animId = 0;
    let frameCount = 0;

    const animate = () => {
      animId = requestAnimationFrame(animate);
      frameCount++;
      const t = clock.getElapsedTime();
      const { mood: m, speaking: isSpeaking, listening: isListening, variant: curVar } = stateRef.current;

      const pal = MOOD_PALETTES[m] || MOOD_PALETTES.CALM;
      targetPrimary.setHex(pal.primary);
      targetRim.setHex(pal.rim);
      if (m === "CALIBRATING") {
        const sweep = (Math.sin(t * 4.5) + 1) * 0.5;
        targetRim.lerp(new THREE.Color(0xfbbf24), sweep * 0.55);
      }
      primaryColor.lerp(targetPrimary, 0.028);
      rimColor.lerp(targetRim, 0.028);

      let rawAmp = audioLevelRef.current || 0;
      let rawBass = 0;
      let rawMid = 0;
      let rawTreble = 0;
      const freq = audioFreqRef.current;

      if (isSpeaking && freq && freq.length >= 32 && rawAmp > 0.008) {
        let bSum = 0;
        let mSum = 0;
        let tSum = 0;
        for (let i = 1; i < 8; i++) bSum += freq[i];
        for (let i = 8; i < 24; i++) mSum += freq[i];
        for (let i = 24; i < 48 && i < freq.length; i++) tSum += freq[i];
        rawBass = Math.tanh((bSum / (7 * 255)) * 1.35);
        rawMid = Math.tanh((mSum / (16 * 255)) * 1.45);
        rawTreble = Math.tanh((tSum / (24 * 255)) * 1.55);
        rawAmp = Math.tanh(rawAmp * 1.15);
      } else if (isSpeaking) {
        rawAmp = 0.32 + Math.abs(Math.sin(t * 10.5)) * 0.34;
        rawBass = 0.28 + Math.abs(Math.sin(t * 7.0)) * 0.32;
        rawMid = 0.30 + Math.abs(Math.cos(t * 13.5)) * 0.34;
        rawTreble = 0.22 + Math.abs(Math.sin(t * 18.0)) * 0.28;
      } else if (m === "CALIBRATING") {
        rawAmp = 0.24 + Math.sin(t * 5.5) * 0.12;
        rawMid = 0.30;
      } else if (isListening) {
        rawAmp = 0.12 + Math.sin(t * 4.2) * 0.05;
        rawMid = 0.16;
      }

      smoothAmp += (rawAmp - smoothAmp) * 0.20;
      smoothBass += (rawBass - smoothBass) * 0.20;
      smoothMid += (rawMid - smoothMid) * 0.20;
      smoothTreble += (rawTreble - smoothTreble) * 0.20;

      // Smoothly transition shader weights between the 4 Orb Design Variants
      let modeNum = 0.0;
      let targetOuterOp = 0.22;
      let targetInnerOp = 0.18;
      let targetRimPow = 1.85;
      let targetCloudOp = 0.88;
      let targetScallopOp = 0.11 + smoothAmp * 0.14;
      let targetRingOp = 0.0;

      if (curVar === "classic_aether") {
        modeNum = 1.0;
        targetOuterOp = 0.82;
        targetInnerOp = 0.58;
        targetRimPow = 2.45;
        targetCloudOp = 0.52;
        targetScallopOp = 0.24 + smoothAmp * 0.28;
      } else if (curVar === "quantum_nebula") {
        modeNum = 2.0;
        targetOuterOp = 0.06;
        targetInnerOp = 0.10;
        targetRimPow = 1.55;
        targetCloudOp = 0.94;
        targetScallopOp = 0.04;
      } else if (curVar === "tars_lattice") {
        modeNum = 3.0;
        targetOuterOp = 0.12;
        targetInnerOp = 0.14;
        targetRimPow = 2.1;
        targetCloudOp = 0.90;
        targetScallopOp = 0.18 + smoothAmp * 0.22;
        targetRingOp = 0.24 + smoothAmp * 0.20;
      }

      atomUniforms.uVariantMode.value = modeNum;
      outerUniforms.uOpacity.value += (targetOuterOp - outerUniforms.uOpacity.value) * 0.08;
      innerMemUniforms.uOpacity.value += (targetInnerOp - innerMemUniforms.uOpacity.value) * 0.08;
      outerUniforms.uRimPower.value += (targetRimPow - outerUniforms.uRimPower.value) * 0.08;
      atomUniforms.uCloudOpacity.value += (targetCloudOp - atomUniforms.uCloudOpacity.value) * 0.08;
      ringMat1.opacity += (targetRingOp - ringMat1.opacity) * 0.08;
      ringMat1.color.copy(rimColor);

      const wanderSpeed = isSpeaking ? 1.65 + smoothAmp * 2.1 : 0.32;
      spikeAngle1 += 0.015 * wanderSpeed;
      spikeAngle2 -= 0.019 * wanderSpeed;
      spikeDir1.set(Math.cos(spikeAngle1), Math.sin(spikeAngle1), Math.sin(t * 1.4) * 0.28).normalize();
      spikeDir2.set(Math.cos(spikeAngle2), Math.sin(spikeAngle2), Math.cos(t * 1.7) * 0.28).normalize();

      const updateUniforms = (u: any) => {
        u.uTime.value = t;
        u.uVoiceAmp.value = smoothAmp;
        u.uBass.value = smoothBass;
        u.uMid.value = smoothMid;
        u.uTreble.value = smoothTreble;
        u.uSpikeDir1.value.copy(spikeDir1);
        u.uSpikeDir2.value.copy(spikeDir2);
        if (u.uPrimaryColor) u.uPrimaryColor.value.copy(primaryColor);
        u.uRimColor.value.copy(rimColor);
      };
      updateUniforms(outerUniforms);
      updateUniforms(innerMemUniforms);
      updateUniforms(atomUniforms);

      const posAttr = scallopGeo.attributes.position as THREE.BufferAttribute;
      const arr = posAttr.array as Float32Array;
      for (let i = 0; i <= scallopSegments; i++) {
        const a = (i / scallopSegments) * Math.PI * 2;
        const petals = Math.abs(Math.sin(a * 6.0 + t * 0.45)) * (0.06 + smoothMid * 0.07);
        const r = 0.66 + petals;
        arr[i * 3] = Math.cos(a) * r;
        arr[i * 3 + 1] = Math.sin(a) * r;
        arr[i * 3 + 2] = 0;
      }
      posAttr.needsUpdate = true;
      scallopMat.color.copy(rimColor);
      scallopMat.opacity = targetScallopOp;
      coreDotsMat.color.copy(rimColor);
      ambMat.color.copy(rimColor);

      const moodPace = (MOOD_PALETTES[m] || MOOD_PALETTES.CALM).pace;
      const rotBoost = (m === "CALIBRATING" ? 2.2 : isSpeaking ? 1.38 : 1.0) * moodPace;
      root.position.y = Math.sin(t * 1.4 * Math.min(1.3, moodPace)) * 0.055;
      outerShell.rotation.y += 0.0024 * rotBoost;
      outerShell.rotation.x = Math.sin(t * 0.32) * 0.14;
      innerMemShell.rotation.y -= 0.0032 * rotBoost;
      innerMemShell.rotation.z += 0.0018 * rotBoost;
      atomicCloud.rotation.y += 0.0020 * rotBoost;
      atomicCloud.rotation.x = Math.sin(t * 0.26) * 0.11;

      tarsRingsGroup.rotation.y -= 0.006 * rotBoost;
      tarsRingsGroup.rotation.z += 0.004 * rotBoost;

      coreGroup.rotation.y += 0.0075 * rotBoost;
      coreGroup.rotation.x = Math.sin(t * 0.48) * 0.20;
      const coreBreath = 1.0 + Math.sin(t * 2.2) * 0.025 + smoothBass * 0.065;
      coreGroup.scale.setScalar(coreBreath);
      ambientSparks.rotation.y -= 0.0016;

      if (!contextLost) {
        renderer.render(scene, camera);
      }

      // Mirror live rendered orb onto the glossy dark obsidian floor underneath
      if (!contextLost && showReflection && reflectCanvasRef.current && frameCount % 2 === 0) {
        const rCanvas = reflectCanvasRef.current;
        const rCtx = rCanvas.getContext("2d");
        if (rCtx) {
          const rw = rCanvas.width;
          const rh = rCanvas.height;
          const destH = Math.round(rh * 1.52);
          const originY = Math.round(destH * 0.86 + 4);
          rCtx.clearRect(0, 0, rw, rh);
          rCtx.save();
          rCtx.translate(0, originY);
          rCtx.scale(1, -1);
          rCtx.globalAlpha = 0.68;
          rCtx.drawImage(renderer.domElement, 0, 0, rw, destH);
          rCtx.restore();
        }
      }
    };

    animate();

    const handleResize = () => {
      if (!container) return;
      const w = container.clientWidth || 520;
      const h = container.clientHeight || 500;
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h);
    };
    window.addEventListener("resize", handleResize);

    return () => {
      window.removeEventListener("resize", handleResize);
      cancelAnimationFrame(animId);
      detachContextGuards();
      disposeWebGLResources(scene, renderer);
    };
  }, [showReflection]);

  if (!showReflection) {
    return <div ref={mountRef} style={{ width: "100%", height: "100%" }} />;
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", alignItems: "center", width: "100%" }}>
      <div className="orb-hero-wrap">
        <div ref={mountRef} style={{ width: "100%", height: "100%" }} />
      </div>
      <div className="orb-reflection-floor">
        <div className="orb-floor-sheen" />
        <canvas
          ref={reflectCanvasRef}
          width={480}
          height={136}
          style={{ width: "100%", height: "100%", filter: "blur(3.2px)" }}
        />
      </div>
    </div>
  );
};
