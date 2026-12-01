@echo off
rem Instalador de TecBot. Ejecutar dentro del repositorio clonado:
rem   git clone https://github.com/Ero-2/Chatbot-TEC
rem   cd Chatbot-TEC
rem   install.cmd
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
