@echo off
rem Serves this folder on http://localhost:8765 and opens the game (ES modules and GLB files need http, not file://).
cd /d "%~dp0"
start "" http://localhost:8765/index.html
python -m http.server 8765
