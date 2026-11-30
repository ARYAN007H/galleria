import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

import svelteConfig from "./svelte.config.js";

const isTauri = Boolean(process.env.TAURI_ENV_PLATFORM || process.env.TAURI_DEV_HOST);

// https://vitejs.dev/config/
export default defineConfig(async () => ({
    plugins: [svelte(svelteConfig)],
    build: {
        target: "esnext",
    },

    // Prevent Vite from obscuring Rust compiler errors during `tauri dev`
    clearScreen: false,
    // Fixed port 1420 for Tauri desktop dev, port 3000 for browser preview
    server: {
        port: isTauri ? 1420 : 3000,
        strictPort: isTauri,
        host: "0.0.0.0",
    },
}));
