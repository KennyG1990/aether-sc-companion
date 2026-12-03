import * as THREE from "three";

export function createSafeWebGLRenderer(
  options: THREE.WebGLRendererParameters
): THREE.WebGLRenderer | null {
  try {
    const safeOpts: THREE.WebGLRendererParameters = { ...options };
    // Avoid high-performance dual-GPU switches inside Edge WebView2
    delete safeOpts.powerPreference;
    return new THREE.WebGLRenderer(safeOpts);
  } catch {
    return null;
  }
}

export function attachWebGLContextGuards(
  canvas: HTMLCanvasElement,
  onLost?: () => void,
  onRestored?: () => void
): () => void {
  const handleLost = (e: Event) => {
    e.preventDefault();
    onLost?.();
  };
  const handleRestored = () => {
    onRestored?.();
  };
  canvas.addEventListener("webglcontextlost", handleLost, false);
  canvas.addEventListener("webglcontextrestored", handleRestored, false);
  return () => {
    canvas.removeEventListener("webglcontextlost", handleLost, false);
    canvas.removeEventListener("webglcontextrestored", handleRestored, false);
  };
}

function disposeMaterialAndTextures(mat: THREE.Material) {
  const rec = mat as unknown as Record<string, unknown>;
  for (const key of ["map", "alphaMap", "emissiveMap", "normalMap", "roughnessMap", "metalnessMap"]) {
    const tex = rec[key];
    if (tex && typeof (tex as THREE.Texture).dispose === "function") {
      (tex as THREE.Texture).dispose();
    }
  }
  mat.dispose();
}

export function disposeObject3D(root: THREE.Object3D | null | undefined) {
  if (!root) return;
  root.traverse((obj) => {
    const meshLike = obj as THREE.Mesh;
    if (meshLike.geometry && typeof meshLike.geometry.dispose === "function") {
      meshLike.geometry.dispose();
    }
    const mat = meshLike.material as THREE.Material | THREE.Material[] | undefined;
    if (Array.isArray(mat)) {
      mat.forEach((m) => m && disposeMaterialAndTextures(m));
    } else if (mat && typeof mat.dispose === "function") {
      disposeMaterialAndTextures(mat);
    }
  });
}

export function disposeWebGLResources(scene: THREE.Scene, renderer: THREE.WebGLRenderer) {
  try {
    disposeObject3D(scene);
    renderer.renderLists?.dispose();
    renderer.dispose();
    if (typeof renderer.forceContextLoss === "function") {
      renderer.forceContextLoss();
    }
    const el = renderer.domElement;
    if (el && el.parentElement) {
      el.parentElement.removeChild(el);
    }
  } catch {
    // Never throw from cleanup paths
  }
}

export async function safeFetchJson<T = any>(res: Response): Promise<T | null> {
  try {
    return (await res.json()) as T;
  } catch {
    return null;
  }
}
