import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          const normId = id.replace(/\\/g, "/");
          if (normId.includes("/node_modules/three/build/three.core")) {
            return "three-core";
          }
          if (normId.includes("/node_modules/three/")) {
            return "three-engine";
          }
          if (
            normId.includes("/node_modules/react-dom/") ||
            normId.includes("/node_modules/react/") ||
            normId.includes("/node_modules/scheduler/")
          ) {
            return "react-vendor";
          }
          if (normId.includes("/node_modules/lucide-react/")) {
            return "ui-icons";
          }
        },
      },
    },
  },
  server: {
    port: 5173,
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8785",
        changeOrigin: true,
      },
      "/ws": {
        target: "ws://127.0.0.1:8785",
        ws: true,
      },
    },
  },
});
