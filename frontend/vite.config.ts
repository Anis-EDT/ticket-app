import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [react()],
  build: { chunkSizeWarningLimit: 1000 }, // recharts is big; fine for an internal app
  server: {
    port: 5173,
    // Forward /api calls to the Rust backend, so no CORS dance in dev.
    proxy: {
      '/api': 'http://127.0.0.1:3001',
    },
  },
})
