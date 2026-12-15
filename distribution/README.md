# Portable Windows x64 preview

[Download version 2.2.0 for Windows x64](releases/2.2.0/fall-windows-x64.zip?raw=true) · [SHA-256 checksum](releases/2.2.0/fall-windows-x64.zip.sha256)

Extract **fall-windows-x64.zip** in full. Double-click **Start Fall.cmd**, keep the window open and open the printed address in a browser. Select **Rust on this computer** on the final setup screen. The default port stays at 8000 so the browser can find previous saves. The [included guide](windows/README.txt) covers another port, batch runs and opening a recording.

The portable preview is an unsigned ZIP. It contains `fall.exe`, the shared UI, the JavaScript engine, both WebAssembly modules, seven resolved scenarios, the launcher and notices. No installer is needed. The executable finds the site alongside itself, so shortcuts and terminals can use another working directory. Opening `index.html` directly supports JavaScript, the Rust fitter, the browser Rust engine and playback. The native engine requires the local service. If another copy is running, use `& '.\Start Fall.cmd' 8001` from PowerShell in the extracted folder. Browser saves are separate for each port.

## Build on Windows

Use the repository's [Windows development setup](../ARCHITECTURE.md#development-setup-on-windows), Python 3.10 or later and Node.js 18 or later. Run from the repository root.

```powershell
python -B distribution/build_windows.py
```

The [builder](build_windows.py) builds the locked native CLI for `x86_64-pc-windows-msvc` with the C runtime linked statically. It checks direct DLL imports with the MSVC tools and refreshes the site with the ordinary [worker build](../crates/fall-cli/build-worker.mjs). License files come from the Rust sysroot and the locked dependency sources. It checks the UI version against the native CLI version and adds the version and date to the packaged guide. Once packaging succeeds, the builder replaces the ZIP and writes `fall-windows-x64.zip.sha256` next to it. The output under `target/` stays outside Git.

## Check the archive from a development machine

Extract to a new directory, then run these checks from the repository root. The test scripts use Node and headless Edge. The application processes receive a minimal environment with just Windows System32 on their search path.

```powershell
$check = Join-Path 'target' ('Windows test ' + [guid]::NewGuid())
Expand-Archive -LiteralPath target/packages/fall-windows-x64.zip -DestinationPath $check
$app = Join-Path $check 'fall-windows-x64'
node crates/fall-cli/verify-serve.cjs --package "$app"
node crates/fall-cli/verify.cjs "$app/fall.exe"
node crates/fall-cli/verify-preview.cjs --package "$app" --controls
node crates/fall-cli/verify-preview.cjs --package "$app" --controls --fitted
node crates/fall-cli/verify-preview.cjs --package "$app" --replays
node crates/fall-cli/verify-preview.cjs --package "$app" --controls --immediate
node crates/fall-cli/verify-preview.cjs --package "$app" --setups
node crates/fall-cli/verify-preview.cjs --package "$app" --exports
node crates/fall-cli/verify-preview.cjs --package "$app"
```

The [service test](../crates/fall-cli/verify-serve.cjs) starts the extracted executable without a site override in a directory containing a decoy index page. It verifies the real assets and compares full and stopped recordings byte for byte with the CLI. The [browser checks](../crates/fall-cli/verify-preview.cjs) add a test script to a temporary copy of the extracted site, use the packaged executable with an explicit site override and block external DNS. The reference capture reader and the legacy JSON fixture stay in the checkout.

## Check on a clean Windows x64 machine

Copy only the ZIP to a fresh Windows desktop with a browser, disconnect external networking and open Windows PowerShell in the folder containing the ZIP. Paste the following block. It uses standard Windows commands, extracts to a new temporary directory, tests the command line and loopback service from outside the application directory, and leaves two recordings for viewing.

```powershell
$ErrorActionPreference = 'Stop'
$test = Join-Path $env:TEMP ('Fall check ' + [guid]::NewGuid())
Expand-Archive -LiteralPath .\fall-windows-x64.zip -DestinationPath $test
$folder = Join-Path $test 'fall-windows-x64'
$exe = Join-Path $folder 'fall.exe'
$scene = Join-Path $folder 'scenarios\default-fall.v1.json'
$file = Join-Path $test 'sample.fallcap'
& $exe run $scene --output $file --stop-at 0.13745
if ($LASTEXITCODE -ne 0) { throw 'Batch run failed' }

$log = Join-Path $test 'address.txt'
$server = Start-Process -FilePath $exe -ArgumentList 'serve --port 0' -WindowStyle Hidden -PassThru -RedirectStandardOutput $log
try {
    for ($i=0; $i -lt 100 -and !(Get-Content -LiteralPath $log); $i++) {
        Start-Sleep -Milliseconds 100
    }
    $line = Get-Content -LiteralPath $log -First 1
    if ($line -notmatch '^Serving (http://127\.0\.0\.1:\d+/)$') { throw 'Missing server address' }
    $url = $Matches[1]
    $page = Invoke-WebRequest -UseBasicParsing -Uri $url
    if ($page.Content -ne [IO.File]::ReadAllText((Join-Path $folder 'index.html'))) { throw 'Wrong site' }
    $api = $url + 'api/v1/runs'
    $job = Invoke-RestMethod -UseBasicParsing -Method Post -Uri ($api + '?stopAt_s=0.13745') -ContentType 'application/json' -InFile $scene
    $run = $api + '/' + $job.id
    for ($i=0; $i -lt 600 -and $job.state -eq 'running'; $i++) {
        Start-Sleep -Milliseconds 100
        $job = Invoke-RestMethod -UseBasicParsing -Uri $run
    }
    if ($job.state -ne 'finished' -or $job.frameCount -ne 138) { throw 'Unexpected recording' }
    $download = Join-Path $test 'download.fallcap'
    Invoke-WebRequest -UseBasicParsing -Uri ($run + '/capture') -OutFile $download
    if ((Get-FileHash $file).Hash -ne (Get-FileHash $download).Hash) { throw 'Recordings differ' }
    Write-Output "Identical recordings in $test"
} finally {
    if (!$server.HasExited) { $server | Stop-Process }
}
```

In the printed test directory, open `fall-windows-x64\Start Fall.cmd`. Open the address it prints and load `sample.fallcap` with **Load from file**. Verify that the animation and force graphs advance. Try a new native fall, then the browser Rust and JavaScript engines. Open `index.html` directly to check the power-law fit, Rust in browser, JavaScript and file playback without the service. Close the server and remove the temporary folder when finished.

## Verification status

### Version 2.2.0

The [2.2.0 preview](releases/2.2.0/) was built on 2026-12-15. It adds the [variable-exponent fitter](../measurements/drop_fit/exponents/README.md) and explains the two elongation percentages below **Key statistics**. The ZIP contains 1,924,141 bytes. Check it against the [SHA-256 checksum](releases/2.2.0/fall-windows-x64.zip.sha256).

Verified the extracted files and the build's DLL imports. The service and CLI wrote identical recordings for a full fall and two early stops. The default fall reproduced the reference heights and climber-end force at all 4,001 frames.

Headless Edge verified fitted falls, the menu notes and the displayed version through the local service and by opening the extracted HTML directly. Legacy and current recordings played back correctly, including a 638-frame native run. Testing on a clean Windows image remains open.

### Version 2.1.0

The [2.1.0 preview](releases/2.1.0/) was built on 2026-12-13. It includes the [UIAA force-drop correction](../scenarios/comparisons/split-refinement/README.md#verification-in-the-rust-core) in both Rust engines. Verify the 1,916,247-byte download using its [SHA-256 checksum](releases/2.1.0/fall-windows-x64.zip.sha256). The builder writes to `target/packages` and leaves the versioned copies untouched.

Repeating the packaging step with the same executable produced identical bytes. A fresh Windows link changed the executable’s timestamps and debug identifier, so its ZIP had a different checksum. The machine code and every other archive member matched.

The extracted launcher and CLI produced identical recordings through 1.205 s of the [original UIAA case](../scenarios/comparisons/uiaa-damping/release.json). The service test also matched a complete default fall and two early stops byte for byte. Both harness heights and the climber-end force matched the archived default fall at all 4,001 frames.

The portable build links the C runtime statically. Comparing it with an ordinary Cargo release build on the same UIAA input gave small floating-point differences. With 70 initial segments, a 10 µs nominal step, 40 FPS and a 50 ms force averaging window, the maximum difference in current force over those 49 frames was 0.0013 N. The largest rope vertex coordinate difference was about 10 nm.

Headless Edge checked setup controls, fitted and SLS ropes, JavaScript fallback, replay, setup files and recording exports. Direct file launch worked with both browser engines. An independent test on a clean Windows image is still pending.

### Version 2.0.0

The **2.0.0** preview in [releases/2.0.0](releases/2.0.0/) was built on 2026-12-13 and is 1,902,926 bytes. Its SHA-256 is `54979bd0a75934935f24401db7ef9bcf15e3cc418bf762520ad9283771a525ab`. Rebuilding on the same host produced identical bytes. The builder leaves this versioned copy untouched.

The extracted launcher ran from a directory with spaces and non-ASCII characters on Windows x64. Another copy was using port 8000, so the test used `Start Fall.cmd 0` to request a free port. With the floor removed and the wall still present, the launcher and CLI produced identical 151-frame recordings. They also agreed on a complete default fall and two early stops in the [service test](../crates/fall-cli/verify-serve.cjs). Both harness heights and the climber-end force matched the [archived comparison](../scenarios/comparisons/default-fall/README.md) at all 4,001 samples.

Edge ran the Rust engines with SLS and fitted power-law ropes, checked JavaScript fallback and replayed the 638-frame native recording. Direct file launch supported fitting, a WebAssembly fall, JavaScript and playback.

The test workstation has development tools installed. An independent run on a clean Windows image is still pending.
