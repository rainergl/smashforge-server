# Desplegar Servidor Online de SMASH FORGE (Gratis 24/7)

Esta carpeta contiene **solo** el servidor multijugador en Rust (`smashforge-core` + `smashforge-server`, menos de 250 KB) listo para desplegar en **Render** o **Koyeb** en plan gratuito.

## Opción A — Render (Recomendada, 3 pasos)
1. Sube esta carpeta `smashforge-server-nube` a un repositorio de **GitHub** (puede ser privado o público).
2. Entra a [https://dashboard.render.com](https://dashboard.render.com) → **New +** → **Web Service** → conecta tu repositorio.
3. Render detectará el `Dockerfile` automáticamente:
   - **Language / Runtime:** `Docker`
   - **Instance Type:** `Free`
   - **Health Check Path:** `/health`
   - Clic en **Deploy Web Service**.
4. En ~1 minuto te dará una URL como `https://smashforge-server.onrender.com`.
   - Para el juego se usa con `wss://`: **`wss://smashforge-server.onrender.com`**

## Opción B — Koyeb (Gratis, menor latencia / menos sueño)
1. Sube esta carpeta a **GitHub**.
2. Entra a [https://app.koyeb.com](https://app.koyeb.com) → **Create Web Service** → **GitHub** → selecciona el repo.
3. En **Builder** elige **Dockerfile**, puerto **`10000`** (Koyeb inyecta `PORT` automáticamente) y **Health check HTTP** en `/health`.
4. Al desplegar te dará `https://tu-app.koyeb.app` → en el juego: **`wss://tu-app.koyeb.app`**.

## Cómo compilar la APK con tu URL ya precargada
Ejecuta en PowerShell:
```powershell
powershell -ExecutionPolicy Bypass -File "c:\Users\DTD\Downloads\JUEGO\smashforge-rs-nuevo\scripts\build_android_apk.ps1" -ServerUrl "wss://TU-SERVIDOR.onrender.com"
```
¡Listo! La APK quedará lista con tu servidor guardado por defecto para pasársela a tu colega.
