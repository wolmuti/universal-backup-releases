@echo off
cd /d "%~dp0"
copy /b "UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.001"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.002"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.003"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.004"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.005"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.006"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.007"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.008"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.009"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.010"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.011"+"UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso.012" "UniversalBackup_0.1.0-beta.3_DisasterRecovery.iso"
if errorlevel 1 (echo ERRORE: servono tutte le parti in questa cartella / ERROR: all parts must be in this folder) else (echo Fatto / Done)
pause
