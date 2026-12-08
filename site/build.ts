// Builds the site into site/dist. opensource.rising.sh serves one path per
// project, so the pages go under dist/skytable/. Cloudflare reads _headers only
// at the root of dist.
import { cp, mkdir, rename, rm } from "node:fs/promises";
import { join } from "node:path";

const site = import.meta.dir;
const dist = join(site, "dist");
const base = join(dist, "skytable");
const url = "https://opensource.rising.sh/skytable/";

await rm(dist, { recursive: true, force: true });

const folio = Bun.spawnSync(["bunx", "folio", "build", "--url", url], {
  cwd: site,
  stdio: ["inherit", "inherit", "inherit"],
});
if (folio.exitCode !== 0) throw new Error("folio build failed");

await mkdir(dist, { recursive: true });
await cp(join(site, ".folio"), base, { recursive: true });
await rm(join(site, ".folio"), { recursive: true, force: true });

if (await Bun.file(join(base, "_headers")).exists()) {
  await rename(join(base, "_headers"), join(dist, "_headers"));
}
