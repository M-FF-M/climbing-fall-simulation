/**
 * Run a resolved 3D scenario in a dedicated browser worker. Supply either
 * the original JSON text or its parsed object. Each response reports accepted
 * solver time, including batches with no scheduled frame. The first batch
 * contains the release frame. An AbortSignal stops after the outstanding
 * batch and retains every accepted frame and scene event.
 *
 * onBatch({frames, events, run, scene?}) may return a promise. It completes
 * before the next request, so the worker cannot outpace the consumer. A solver
 * failure returns the partial result with run.outcome === 'failed' and a
 * reason. Invalid input and worker loading errors reject the promise.
 */
export function runSpatialFall(scenario, options) {
    return runInWorker(() => new Worker(new URL('./spatial-worker.mjs', import.meta.url), {type:'module'}),
        scenario, options);
}

/** Both launch modes use this same batch and cancellation protocol. */
export function runInWorker(createWorker, scenario, {signal, onBatch, stepsPerBatch = 128} = {}) {
    return new Promise((resolve, reject) => {
        const worker = createWorker();
        const frames = [];
        const events = [];
        function fail(error) {
            worker.terminate();
            reject(error);
        }
        worker.onerror = event => fail(new Error(event.message || 'Spatial worker failed'));
        worker.onmessageerror = () => fail(new Error('Could not read the spatial worker reply'));
        worker.onmessage = async ({data}) => {
            try {
                if (data.error) throw Error(data.error);
                for (const frame of data.frames) frames.push(frame);
                for (const event of data.events) events.push(event);
                if (onBatch) await onBatch(data);
                if (data.run.outcome === 'running') {
                    // This is the only outstanding request. A stop can never
                    // overtake frames that have already been calculated.
                    worker.postMessage(signal?.aborted ? {type:'cancel'} : {type:'advance', steps:stepsPerBatch});
                } else {
                    worker.terminate();
                    resolve({frames, run:data.run, scene:{...data.scene, events}});
                }
            } catch (error) {
                fail(error);
            }
        };
        try {
            worker.postMessage({type:'start', scenario});
        } catch (error) {
            fail(error);
        }
    });
}
