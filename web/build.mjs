import { build } from "esbuild";
import { mkdir, readFile, writeFile } from "node:fs/promises";
const result = await build({
  entryPoints: ["main.tsx"],
  bundle: true,
  minify: true,
  write: false,
  define: { "process.env.NODE_ENV": '"production"' },
});
await mkdir("dist", { recursive: true });
await writeFile(
  "dist/index.html",
  `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>RangeRate • Observation console</title><style>${await readFile("style.css")}</style><div id="root"></div><script>${result.outputFiles[0].text.replaceAll(/<\/script/gi, "<\\/script")}</script></html>`,
);
