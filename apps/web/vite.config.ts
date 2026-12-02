import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// In development the Rust API runs on :8080 (cargo run -p edt-api).
// In production the API serves this build itself (web_dir in edt.toml).
const api = process.env.EDT_API_URL ?? "http://127.0.0.1:8080";

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: { "/api": api, "/health": api },
  },
});
