@echo off
title Climbing Fall Simulation
echo Open the local address printed below in your browser.
echo Keep this window open while using the simulator.
echo Press Ctrl+C or close this window to stop the server.
echo.
if "%~1"=="" (
    "%~dp0fall.exe" serve
) else (
    "%~dp0fall.exe" serve --port "%~1"
)
if errorlevel 1 (
    echo If port 8000 is busy, see README.txt for an alternate port.
    pause
)
