import tailwind from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

const engine = process.env.ENGINE ?? 'http://127.0.0.1:8038'
export default defineConfig({
  plugins: [react(), tailwind()],
  build: { target: 'es2023' },
  server: { proxy: { '/api': engine, '/pic': engine, '/opensearch.xml': engine, '/lite': engine } },
})
