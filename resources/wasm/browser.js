/** Resolve the fitter and spatial worker for the current page. HTTP keeps
 * its ordinary module URLs and only loads the chosen engine. The file bundle
 * is a classic script, so a browser can read it without a local server.
 */
const BrowserRust = (() => {
  const local = location.protocol === 'file:';
  if (local) {
    // The setup runs on window.load, which waits for this script. If the
    // bundle is missing the JavaScript engine and replay reader still work.
    const script = document.createElement('script');
    script.src = 'resources/wasm/file-modules.js';
    document.head.appendChild(script);
  }

  // Reuse a single URL per module for the lifetime of the page, including
  // when a fit is cancelled and retried. The browser releases it on unload.
  const urls = {};
  function localUrl(key) {
    const source = globalThis.fallFileModules[key];
    return urls[key] ??= URL.createObjectURL(new Blob([source], {type:'text/javascript'}));
  }

  return {
    get available() {
      if (typeof Worker !== 'function' || typeof WebAssembly !== 'object') return false;
      if (!local) return ['http:', 'https:'].includes(location.protocol);
      return ['fit', 'spatial', 'run'].every(key => !!globalThis.fallFileModules?.[key]);
    },
    fitWorker() {
      if (local) return new Worker(localUrl('fit'));
      return new Worker('resources/wasm/fit-worker.mjs', {type:'module'});
    },
    async run(scenario, options) {
      if (local) return globalThis.fallFileModules.run(() => new Worker(localUrl('spatial')), scenario, options);
      const {runSpatialFall} = await import('./spatial-run.mjs');
      return runSpatialFall(scenario, options);
    }
  };
})();
