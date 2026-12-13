import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      '/rooms': {
        target: 'http://127.0.0.1:3000',
        changeOrigin: true,
        // 事件流走 ws://<dev-host>/rooms/:id/stream，必须让同一条代理支持 upgrade，
        // 否则浏览器连不上 WS，前端收不到 GameStarted/ActionRequired 等事件。
        ws: true,
      },
      '/ws': {
        target: 'ws://127.0.0.1:3000',
        ws: true,
      },
    },
  },
});
