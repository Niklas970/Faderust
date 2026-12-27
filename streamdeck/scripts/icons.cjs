// Renders icons/*.svg to the PNGs in the plugin folder (1x and @2x).
// Needs Playwright with Chromium: node scripts/icons.cjs
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright");

const root = path.join(__dirname, "..");
const imgs = path.join(root, "com.niklas970.faderust.sdPlugin", "imgs");

// source → [target without extension, 1x size]
const icons = {
  "plugin-icon": ["plugin/icon", 256],
  category: ["plugin/category", 28],
  "volume-key": ["actions/volume/key", 72],
  "strip-key": ["actions/strip/key", 72],
  "master-key": ["actions/master/key", 72],
  "mute-on": ["actions/mute/on", 72],
  "mute-off": ["actions/mute/off", 72],
  "select-key": ["actions/select/key", 72],
  "select-on": ["actions/select/on", 72],
  "select-master": ["actions/select/master", 72],
  "select-master-on": ["actions/select/master-on", 72],
  "select-clear": ["actions/select/clear", 72],
  "group-up": ["actions/group/up", 72],
  "group-down": ["actions/group/down", 72],
  "level-key": ["actions/level/key", 72],
  "media-key": ["actions/media/key", 72],
  "record-off": ["actions/record/off", 72],
  "record-on": ["actions/record/on", 72],
  "list-strip-key": ["actions/strip/icon", 20],
  "list-master-key": ["actions/master/icon", 20],
  "list-volume-key": ["actions/volume/icon", 20],
  "list-mute-on": ["actions/mute/icon", 20],
  "list-preset-key": ["actions/preset/icon", 20],
  "list-device-key": ["actions/device/icon", 20],
  "list-mute-off": ["actions/panic/list", 20],
  "list-level-key": ["actions/level/list", 20],
  "list-group-up": ["actions/group/list", 20],
  "list-select-key": ["actions/select/list", 20],
  "list-selmute-on": ["actions/selmute/list", 20],
  "list-media-key": ["actions/media/list", 20],
  "list-page-key": ["actions/page/list", 20],
  "list-back-key": ["actions/back/list", 20],
  "list-record-off": ["actions/record/list", 20],
  "page-key": ["actions/page/key", 72],
  "back-key": ["actions/back/key", 72],
  "selmute-on": ["actions/selmute/on", 72],
  "selmute-off": ["actions/selmute/off", 72],
  "strip-plain": ["actions/strip/plain", 72],
  "volume-plain": ["actions/volume/plain", 72],
  "select-plain": ["actions/select/plain", 72],
  "select-on-plain": ["actions/select/on-plain", 72],
  "preset-key": ["actions/preset/key", 72],
  "preset-active": ["actions/preset/active", 72],
  "device-key": ["actions/device/key", 72],
  "device-active": ["actions/device/active", 72],
};

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  for (const [src, [target, size]] of Object.entries(icons)) {
    const svg = fs.readFileSync(path.join(root, "icons", `${src}.svg`), "utf8");
    for (const [scale, suffix] of [[1, ""], [2, "@2x"]]) {
      const px = size * scale;
      await page.setViewportSize({ width: px, height: px });
      await page.setContent(
        `<style>html,body{margin:0;background:transparent}svg{display:block;width:${px}px;height:${px}px}</style>${svg}`,
      );
      const file = path.join(imgs, `${target}${suffix}.png`);
      fs.mkdirSync(path.dirname(file), { recursive: true });
      await page.locator("svg").first().screenshot({ path: file, omitBackground: true });
    }
  }
  await browser.close();
})();
