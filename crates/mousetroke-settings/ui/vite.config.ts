import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri 期望固定端口；生产构建产物输出到 ui/dist（tauri.conf.json frontendDist）
export default defineConfig({
  plugins: [react(), {
    // In the packaged app the WebView and desktop renderer share the same
    // embedded drawings. Leave dev-server imports and SSR tests untouched.
    name: "native-pet-art",
    apply: "build",
    enforce: "pre",
    load(id) {
      const path = id.split("?")[0].replaceAll("\\", "/").split("/mousetroke-labs/assets/pet/")[1];
      if (path && /\.(png|svg)$/.test(path) && !/\/(head|front)\.svg$/.test(path)) {
        return `export default ${JSON.stringify("/pet/" + path)}`;
      }
    },
  }],
  clearScreen: false,
  // 词条文件在前端工程目录之外（仓库根 i18n/），开发服务器要放行读取
  server: { port: 5174, strictPort: true, fs: { allow: ["../../.."] } },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true, sourcemap: false },
});
