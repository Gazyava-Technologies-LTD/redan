import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    watch: {
      ignored: ["**/src-tauri/**", "**/.temp/**", "**/*.exe", "**/*.log"],
    },
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
});
