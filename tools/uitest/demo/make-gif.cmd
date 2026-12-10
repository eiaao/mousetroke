@echo off
rem README demo GIF: docs\images\mousetroke-demo.gif
rem Needs ffmpeg on PATH, tools\uitest\node_modules (npm ci), Edge.
rem 1) bash tools/uitest/stage.sh   (ui\dist + mock + readme-zh.json + catalog-zh.json -> target\uistage)
rem 2) python -m http.server 8765 --bind 127.0.0.1   (in target\uistage, keep running)
rem 3) tools\uitest\demo\make-gif.cmd
setlocal
set T=%~dp0..\..\..\target\demo-gif
rmdir /s /q "%T%" 2>nul
mkdir "%T%\scene" "%T%\ui" "%T%\ui12" "%T%\all"
cd /d %~dp0..
node demo-frames.mjs "%~dp0scene.html" "%T%\scene" 12 || exit /b 1
node demo-ui.mjs "%T%\ui" || exit /b 1
cd /d "%T%"
ffmpeg -v error -y -f concat -safe 0 -i ui\list.ffconcat -vf "fps=12,scale=960:540:flags=lanczos" ui12\%%04d.png || exit /b 1
set /a N=0
for %%f in (scene\*.png ui12\*.png) do call :add "%%f"
ffmpeg -v error -y -framerate 12 -i all\%%04d.png -vf "split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" "%~dp0..\..\..\docs\images\mousetroke-demo.gif" || exit /b 1
echo done
exit /b 0
:add
set "P=0000%N%"
copy /y %1 "all\%P:~-4%.png" >nul
set /a N+=1
exit /b 0
