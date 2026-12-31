# MonoDrop

**Descargador universal minimalista de video y audio**, construido **100% en Rust puro** con interfaz nativa acelerada por GPU (`eframe` / `egui`, sin WebView2, sin Electron ni HTML/CSS/JS) y diseño *Editorial* en alto contraste (modo oscuro y claro).

Descarga videos en hasta 4K o extrae únicamente el audio en el formato que necesites desde YouTube, TikTok, Instagram, X (Twitter), Facebook, Twitch, Reddit, SoundCloud, Vimeo y **más de 1,800 sitios y redes sociales**.

---

## Descarga directa (usuarios)

> **[Descargar la última versión desde Releases →](https://github.com/Copledot/MonoDrop/releases/latest)**

1. **Windows:** entra a [**Releases**](https://github.com/Copledot/MonoDrop/releases/latest) y descarga **`install.exe`** (o `MonoDrop.exe` portable).
2. **Android:** descarga **`MonoDrop-android-arm64.apk`** *(recomendado para celulares modernos)* o **`MonoDrop-android-universal.apk`** desde [**Releases**](https://github.com/Copledot/MonoDrop/releases/latest) e instálalo directamente en tu dispositivo.
3. Abre **MonoDrop** y pega o comparte cualquier enlace.

> **Nota:** Si Windows SmartScreen muestra un aviso por ser una aplicación open source sin firma comercial, haz clic en **Más información → Ejecutar de todas formas**.

---

## Funcionalidades principales

- **Compatibilidad universal (+1,800 fuentes):** soporta las principales redes sociales y plataformas de video y audio gracias a `yt-dlp` y `FFmpeg`.
- **Análisis automático de enlaces:** al pegar una URL, detecta título, autor/canal, miniatura, duración, plataforma y las **calidades reales disponibles** (4K, 2K, 1080p, 720p, 480p, 360p, FPS y tamaño estimado).
- **Modo Video + Audio:** elige la resolución deseada (o *Mejor disponible*) y el contenedor (`MP4`, `MKV` o `WEBM`), con opción para incrustar subtítulos.
- **Modo Solo Audio:** extrae y convierte audio en `MP3`, `M4A`, `FLAC`, `WAV`, `OPUS`, `OGG` o `AAC` con selector de bitrate (`Mejor / Original`, `320`, `256`, `192` o `128 kbps`), conservando metadatos y carátula.
- **Cola e historial persistente con Pausa y Reanudación:** progreso en vivo, velocidad, tamaño, ETA, pausa/reanudación (`--continue`), recuperación automática tras cierre forzoso y confirmación al cerrar con descargas activas.
- **Ventana de Ajustes (`⚙`):** configura límite de velocidad, fragmentos concurrentes, reintentos, proxy opcional, metadatos/carátula, idioma y actualizaciones.
- **Opciones avanzadas:** cookies del navegador (Edge, Chrome, Firefox, Brave, Opera), playlists completas y selector nativo de carpeta.
- **9 idiomas integrados:** Español, English, 简体中文, 繁體中文, Italiano, Français, Português, 日本語 y Deutsch (cambiables desde *Ajustes*).
- **Ultra eficiente:** `0% CPU` en reposo (interfaz dirigida por eventos) y carga bajo demanda de fuentes CJK.
- **Actualizaciones:** botón para actualizar `yt-dlp` y comprobación automática de nuevas versiones en GitHub Releases.

---

## Stack tecnológico

- **Interfaz nativa GPU (100% Rust):** `eframe` / `egui` (OpenGL, sin WebView2, sin Electron, sin HTML/CSS/JS)
- **Motor asíncrono y utilidades:** `tokio`, `reqwest`, `image`, `rfd`, `arboard`, `dirs`
- **Descarga y conversión multimedia:** `yt-dlp` + `FFmpeg`
- **Instalador Windows:** Inno Setup 6
- **App Android (`/android`):** Kotlin 2.0 + Jetpack Compose (Material 3 Expressive) + `youtubedl-android` (`yt-dlp` + `FFmpeg` embebidos) + MediaStore / SAF + Foreground Service

---

## Compilar desde el código fuente (desarrolladores)

### 1. Instalar Rust
Instala la toolchain estable desde [rustup.rs](https://rustup.rs/).

### 2. Dependencias del sistema por plataforma

#### Windows
- [Visual Studio C++ Build Tools (MSVC)](https://visualstudio.microsoft.com/visual-cpp-build-tools/) *(no requiere WebView2)*.
- *(Opcional, solo para empaquetar `install.exe`)* [Inno Setup 6](https://jrsoftware.org/isinfo.php).

#### Debian / Ubuntu
```bash
sudo apt update && sudo apt install -y \
  pkg-config libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libgl1-mesa-dev libssl-dev
```

#### Fedora
```bash
sudo dnf install -y \
  pkg-config gtk3-devel libxcb-devel libxkbcommon-devel mesa-libGL-devel openssl-devel
```

#### Arch Linux
```bash
sudo pacman -S --needed \
  pkgconf gtk3 libxcb libxkbcommon mesa openssl
```

#### macOS
- [Xcode Command Line Tools](https://developer.apple.com/xcode/resources/):
```bash
xcode-select --install
```

### 3. Compilar y probar
```bash
git clone https://github.com/Copledot/MonoDrop.git
cd MonoDrop
cargo build --release
```
El ejecutable quedará en `target/release/monodrop` (`.exe` en Windows).

Para verificación de calidad y tests unitarios (headless):
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

### 4. Generar el instalador de Windows (`dist\install.exe`)
```powershell
powershell -ExecutionPolicy Bypass -File .\build_installer.ps1
```

---

## Contribuciones

¡Las contribuciones son bienvenidas! Lee [CONTRIBUTING.md](CONTRIBUTING.md) para ver cómo proponer mejoras o reportar errores.

## Licencia

Distribuido bajo la licencia **MIT**. Consulta [LICENSE](LICENSE) para más información.
