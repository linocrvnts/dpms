import { defineConfig, loadEnv } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), 'VITE_')
  const apiUrl = env.VITE_API_URL || 'http://localhost:8080'

  return {
    plugins: [vue()],
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('./src', import.meta.url)),
      },
    },
    test: {
      environment: 'node',
      include: ['src/**/*.test.js'],
    },
    server: {
      proxy: {
        // Proxy /graphql and /auth/* to the backend dev server.
        // This avoids CORS issues entirely during local development —
        // the browser sees everything on the same origin (localhost:5173).
        '/graphql': {
          target:      apiUrl,
          changeOrigin: true,
        },
        '/auth': {
          target:      apiUrl,
          changeOrigin: true,
        },
        '/health': {
          target:      apiUrl,
          changeOrigin: true,
        },
      },
    },
  }
})
