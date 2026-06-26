// A Cesium ImageryProvider backed by a PMTiles archive. pmtiles.js fetches each
// tile with an HTTP Range request straight against the .pmtiles URL (e.g. on S3)
// — no tile server. Raster XYZ tiles map 1:1 onto Cesium's WebMercatorTilingScheme.
import { PMTiles } from "https://esm.sh/pmtiles@3";

export function createPMTilesImagery(url, { maximumLevel = 12, credit } = {}) {
  const pm = new PMTiles(url);

  return new (class {
    constructor() {
      this.tileWidth = 256;
      this.tileHeight = 256;
      this.minimumLevel = 0;
      this.maximumLevel = maximumLevel;
      this.tilingScheme = new Cesium.WebMercatorTilingScheme();
      this.rectangle = this.tilingScheme.rectangle;
      this.errorEvent = new Cesium.Event();
      this.credit = credit ? new Cesium.Credit(credit, true) : undefined;
      this.hasAlphaChannel = true; // tiles outside the archive render transparent
      this.tileDiscardPolicy = undefined;
      this.proxy = undefined;
    }
    get ready() { return true; }
    get readyPromise() { return Promise.resolve(true); }
    getTileCredits() { return undefined; }
    pickFeatures() { return undefined; }
    async requestImage(x, y, level) {
      try {
        const t = await pm.getZxy(level, x, y);
        if (!t || !t.data) return undefined; // no tile here → transparent
        return await createImageBitmap(new Blob([t.data], { type: "image/jpeg" }));
      } catch {
        return undefined;
      }
    }
  })();
}
