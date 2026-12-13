// The worker owns one world for its lifetime. Only the release and the next
// requested batch cross the message boundary. The caller acknowledges each
// reply before requesting more work, leaving a cancellation point between them.
export function listenForFall(load) {
    let wasm;

    async function start(scenario) {
        if (wasm) throw Error('This worker already has a run');
        wasm = await load();
        const bytes = new TextEncoder().encode(typeof scenario === 'string' ? scenario : JSON.stringify(scenario));
        const pointer = wasm.fall_input(bytes.length);
        new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);
        return wasm.fall_start();
    }

    async function handle(message) {
        let length;
        if (message.type === 'start') {
            length = await start(message.scenario);
        } else {
            if (!wasm) throw Error('Start the worker before advancing it');
            if (message.type === 'cancel') {
                length = wasm.fall_batch(0);
            } else if (message.type === 'advance') {
                const steps = message.steps;
                if (!Number.isInteger(steps) || steps < 1 || steps > wasm.fall_max_steps()) {
                    throw RangeError(`Batch size must be 1 through ${wasm.fall_max_steps()} steps`);
                }
                length = wasm.fall_batch(steps);
            } else {
                throw Error('Unknown worker message');
            }
        }
        // Rust can grow memory during any operation. Obtain a fresh view only
        // after the call has completed, while the reply still owns these bytes.
        const bytes = new Uint8Array(wasm.memory.buffer, wasm.fall_reply_ptr(), length);
        const reply = JSON.parse(new TextDecoder().decode(bytes));
        self.postMessage(reply);
        if (reply.error || reply.run.outcome !== 'running') self.close();
    }

    // Keep requests in arrival order even during the asynchronous module fetch.
    let pending = Promise.resolve();
    self.onmessage = ({data}) => {
        pending = pending.then(() => handle(data)).catch(error => {
            self.postMessage({error: error.message});
            self.close();
        });
    };
}

// The build script imports the same listener for direct file launch.
// Only a real module worker needs to fetch the binary over HTTP.
if (typeof WorkerGlobalScope !== 'undefined') {
    listenForFall(async () => {
        const url = new URL('./fall_runner.wasm', import.meta.url);
        const response = await fetch(url);
        if (!response.ok) throw Error(`Could not load ${url.pathname} (HTTP ${response.status})`);
        const {instance} = await WebAssembly.instantiate(await response.arrayBuffer(), {});
        return instance.exports;
    });
}
