Climbing Fall Simulation
Windows x64 preview

GET STARTED

1. Extract the entire ZIP into a folder you can write to.
2. Double-click Start Fall.cmd. Keep its window open.
3. Open the printed http://127.0.0.1 address in a recent Edge or Chrome.
4. Choose a setup. On the last screen, choose the simulation engine.
   "Rust on this computer" uses the included executable. "Rust in browser"
   uses WebAssembly. JavaScript runs the original linear or SLS models.
5. Download any recordings you want to keep. Close the console or press
   Ctrl+C when finished.

This runs locally. No Internet connection or developer tools are needed.
Double-clicking the launcher uses http://127.0.0.1:8000/. If port 8000 is
busy, open PowerShell in the extracted folder and choose another port.

    & '.\Start Fall.cmd' 8001

Open the address printed by the command. Browser saves belong to that
address, including its port. Opening index.html directly also supports
JavaScript, Rust in browser, the power-law fitter and replay viewing.
Use Start Fall.cmd and the printed address to run Rust on this computer.

RUN AN EXAMPLE FROM POWERSHELL

Open PowerShell in the extracted folder. For a four-second default fall,
run this command on one line.

    .\fall.exe run scenarios\default-fall.v1.json --output my-fall.fallcap

Use a new output name for each run. Press Ctrl+C to keep a partial result.
To watch the fall, select "Load from file" in the simulator and choose
my-fall.fallcap. The scenarios folder contains the resolved inputs for
fall.exe run, including ift-drop4.v4.json with the fitted power-law rope.
Editable .setup.json files belong to the browser's setup form.

The simulation is an educational model. Do not rely on its predictions
for climbing safety decisions.

See LICENSE.md and the licenses directory for acknowledgments.
