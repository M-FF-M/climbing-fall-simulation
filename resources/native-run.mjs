async function request(path, options) {
    const response = await fetch(path,options);
    if (!response.ok) {
        const detail = await response.json().catch(() => ({}));
        throw Error(detail.error || `Native service returned HTTP ${response.status}.`);
    }
    return response;
}

/** Stop the background solver by job ID. Aborting its download or status
 * request would leave the solver running and discard the accepted prefix.
 */
export async function runNativeFall(scenario, {signal,onProgress}) {
    const start = await request('/api/v1/runs', {method:'POST',
        headers:{'Content-Type':'application/json'}, body:JSON.stringify(scenario)});
    let status = await start.json();
    const job = '/api/v1/runs/'+status.id;
    let stopRequest, stopError;
    const stop = () => {
        stopRequest ??= request(job+'/stop',{method:'POST'}).catch(error => {stopError = error;});
    };
    signal.addEventListener('abort',stop,{once:true});
    try {
        // Stop may have been pressed while the server was accepting the job.
        if (signal.aborted) stop();
        while (status.state === 'running') {
            onProgress(status.run);
            await new Promise(resolve => setTimeout(resolve,80));
            if (stopError) throw stopError;
            status = await (await request(job)).json();
        }
        if (status.state !== 'finished') throw Error(status.error || 'Native recording failed.');
        onProgress(status.run);
        // Keep the original file for downloads and browser saves. The UI
        // needs only a subset of its channels and rerun metadata to play it.
        const file = await (await request(job+'/capture')).blob();
        const {frames, manifest} = await readFallCapture(file);
        return {frames, run:manifest.run, scene:manifest.scene, file};
    } finally {
        signal.removeEventListener('abort',stop);
        if (status.state === 'running') stop();
        await stopRequest;
    }
}
