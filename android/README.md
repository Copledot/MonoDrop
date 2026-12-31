# MonoDrop Android

Versión nativa para Android de **MonoDrop** — descargador universal minimalista de video y audio para más de 1,800 sitios y redes sociales (YouTube, TikTok, Instagram, X, Twitch, SoundCloud, etc.), con diseño monocromo redondeado (oscuro y claro) y motor embebido `yt-dlp` + `FFmpeg`.

> Proyecto completamente independiente de [MonoDrop para Windows/Escritorio](https://github.com/Copledot/MonoDrop).

## Características
- **Compartir directo (`ACTION_SEND`)**: comparte un enlace desde YouTube, TikTok, Instagram o X directo a MonoDrop.
- **Video + opción sin audio (`MUTE`)** y **Solo Audio** (`MP3`, `M4A`, `FLAC`, `WAV`, `OPUS`, `OGG`).
- **Descarga en lote (`LOTE`)**, **presets de 1 clic** opcionales y **buscador + filtros** en la cola.
- **Soporte `cookies.txt`** (via selector de archivos de Android SAF) y **reintento automático ante `HTTP 403`**.
- **Segundo plano (`Foreground Service`)** con progreso en notificaciones y guardado directo en `Downloads/MonoDrop` vía **MediaStore** (aparece al instante en tu Galería y reproductor).
- **9 idiomas en nombre nativo** y actualización de `yt-dlp` integrada.

## Cómo compilar el APK
### Opción 1: Automático en GitHub Actions (sin instalar Android Studio)
1. Crea un repositorio nuevo (ej. `Copledot/MonoDrop-Android`) y sube esta carpeta.
2. GitHub Actions ejecutará los tests y generará los `.apk` instalables (`arm64-v8a` y `universal`) automáticamente en **Actions** o al crear un tag `v1.0.0`.

### Opción 2: Localmente con Android Studio / Gradle
1. Abre `monodrop-android` en Android Studio (o instala JDK 17 + Android SDK API 35).
2. Ejecuta:
   ```bash
   gradle testDebugUnitTest assembleRelease
   ```
3. Los APK quedarán en `app/build/outputs/apk/release/`.
