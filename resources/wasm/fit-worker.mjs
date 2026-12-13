// One rating request per worker. The UI can cancel a long search by
// terminating this worker when a rating changes.
import {fitSingleRope} from './ratings.mjs';

export function listenForRatings(load, fit) {
    self.onmessage = async ({data}) => {
        try {
            const wasm = await load();
            self.postMessage(fit(wasm, data.impactForceKN, data.dynamicPercent, data.staticPercent));
        } catch (error) {
            self.postMessage({error: error.message});
        }
    };
}

if (typeof WorkerGlobalScope !== 'undefined') {
    listenForRatings(async () => {
        const reply = await fetch(new URL('./fall_wasm.wasm', import.meta.url));
        if (!reply.ok) throw Error(`Could not load the rating fitter (HTTP ${reply.status}).`);
        const {instance} = await WebAssembly.instantiate(await reply.arrayBuffer());
        return instance.exports;
    }, fitSingleRope);
}
