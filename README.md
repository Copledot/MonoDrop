# MonoDrop

**Descargador universal minimalista de video y audio para Windows**, construido **100% en Rust puro** con interfaz nativa acelerada por GPU (`eframe` / `egui`, sin WebView2 ni HTML/CSS/JS) y diseño *Editorial* en alto contraste (modo oscuro y claro).

Descarga videos en hasta 4K o extrae únicamente el audio en el formato que necesites desde YouTube, TikTok, Instagram, X (Twitter), Facebook, Twitch, Reddit, SoundCloud, Vimeo y **más de 1,800 sitios y redes sociales**.

---

## Funcionalidades principales

- **Compatibilidad universal (+1,800 fuentes):** soporta las principales redes sociales y plataformas de video y audio gracias a `yt-dlp` y `FFmpeg`.
- **Análisis automático de enlaces:** al pegar una URL, detecta título, autor/canal, miniatura, duración, plataforma y las **calidades reales disponibles** (4K, 2K, 1080p, 720p, 480p, 360p, FPS y tamaño estimado).
- **Modo Video + Audio:** elige la resolución deseada (o *Mejor disponible*) y el contenedor (`MP4`, `MKV` o `WEBM`), con opción para incrustar subtítulos en español e inglés.
- **Modo Solo Audio:** extrae y convierte audio en `MP3`, `M4A`, `FLAC`, `WAV`, `OPUS`, `OGG` o `AAC` con selector de bitrate (`Mejor / Original`, `320`, `256`, `192` o `128 kbps`), conservando metadatos y carátula.
- **Cola de descargas en tiempo real:** progreso en vivo, velocidad, tamaño, ETA, cancelación y acceso directo al archivo en el Explorador.
- **Opciones avanzadas:** cookies del navegador (Edge, Chrome, Firefox, Brave, Opera), playlists completas y selector nativo de carpeta.
- **9 idiomas integrados:** Español, Inglés, Chino simplificado, Chino tradicional, Italiano, Francés, Portugués, Japonés y Alemán (cambiables desde *Acerca de*).
- **Siempre actualizado:** botón integrado para actualizar `yt-dlp` y sistema de **actualizaciones automáticas** vía GitHub Releases.

---

## ¿Por qué MonoDrop?

- **Ultra ligero y rápido:** compilado **100% en Rust** con GPU nativa (`egui`), sin Electron, sin WebView2 y sin dependencias pesadas.
- **Arranque instantáneo y bajo consumo de RAM:** sin navegador embebido ni servidor HTTP local.
- **100% local y de código abierto:** cero publicidad, cero rastreo y código auditable bajo licencia MIT.

---

## Instalación rápida (usuarios)

1. Ve a la sección [**Releases**](https://github.com/Copledot/MonoDrop/releases/latest).
2. Descarga y ejecuta **`install.exe`**.
3. Sigue el asistente de instalación y abre **MonoDrop** desde el Menú Inicio o el Escritorio.

> **Nota:** Si Windows SmartScreen muestra un aviso por ser una aplicación nueva sin firma comercial, haz clic en **Más información → Ejecutar de todas formas**.

---

## Compilar desde el código fuente (desarrolladores)

### Requisitos
- Windows 10 / 11 (x64).
- [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`) + Visual Studio C++ Build Tools.
- *(Opcional, solo para generar `install.exe`)* [Inno Setup 6](https://jrsoftware.org/isinfo.php).

### Compilar el ejecutable
```powershell
git clone https://github.com/Copledot/MonoDrop.git
cd MonoDrop
cargo build --release
```
El binario compilado quedará en `target\release\monodrop.exe`. Al abrirlo por primera vez, si no encuentra `yt-dlp.exe` ni `ffmpeg.exe`, ofrece instalarlos automáticamente con un clic en `%LOCALAPPDATA%\MonoDrop\bin`.

### Generar el instalador (`dist\install.exe`)
```powershell
powershell -ExecutionPolicy Bypass -File .\build_installer.ps1
```

---

## Stack tecnológico

- **Interfaz nativa GPU (100% Rust):** `eframe` / `egui` (OpenGL, sin WebView2, sin Electron, sin HTML/CSS/JS)
- **Motor asíncrono y red:** `tokio`, `reqwest`, `image`, `rfd`, `arboard`
- **Descarga y conversión multimedia:** `yt-dlp` + `FFmpeg`
- **Instalador Windows:** Inno Setup 6

---

## Contribuciones

¡Las contribuciones son bienvenidas! Lee [CONTRIBUTING.md](CONTRIBUTING.md) para ver cómo proponer mejoras o reportar errores.

## Licencia

Distribuido bajo la licencia **MIT**. Consulta [LICENSE](LICENSE) para más información.
