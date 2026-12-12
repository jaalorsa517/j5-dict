import { defineConfig } from "vite";

function fromProjectRoot(relativePath: string): string {
  const pathname = decodeURIComponent(
    new URL(relativePath, import.meta.url).pathname
  );
  // En Windows URL.pathname devuelve "/C:/ruta..."; quitamos la barra inicial antes de la letra de unidad
  return pathname.replace(/^\/([A-Za-z]:)/, "$1");
}

export default defineConfig({
  root: fromProjectRoot("./ui"),
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    outDir: fromProjectRoot("./dist"),
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      input: {
        main: fromProjectRoot("./ui/index.html"),
        overlay: fromProjectRoot("./ui/overlay.html"),
      },
    },
  },
});
