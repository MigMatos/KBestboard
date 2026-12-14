# KBestboard

Estudio de iluminación RGB portable para Windows, con motor de efectos Rust reutilizable y editor WPF nativo. **El adaptador físico actual se limita a la revisión USB comprobada del Machenike K500-B94 RGB.** Un nombre o carcasa parecidos no demuestran compatibilidad de protocolo.

[English](../../README.md) · [Manual](MANUAL.md) · [API y plugins](API.md) · [Compatibilidad](COMPATIBILITY.md) · [Créditos](../../CREDITS.md)

## Descargar y abrir

Descarga el **ZIP portable** de Windows x64 desde [Releases](https://github.com/MigMatos/KBestboard/releases), extráelo en una carpeta escribible y abre `KBestboard.exe`. El primer arranque pregunta si deseas iniciar con Windows. Cerrar el editor mantiene el motor en la bandeja; su menú permite salir completamente. El inicio por usuario se cambia en Ajustes.

El teclado debe tener preparado su modo de iluminación temporal/streaming/música antes de conectar RGB. Cierra otros controladores de iluminación. KBestboard no modifica firmware ni guarda iluminación en el dispositivo. Las revisiones USB y transportes no comprobados permanecen bloqueados.

## Funciones

- Capas, máscaras, paletas, mezclas de color/brillo, rango 0–255, respiración configurable y composiciones por ciclos.
- Entrada/salida editadas junto a la vista previa; acciones luminosas por teclas, combinaciones y tiempos.
- Perfiles con brillo, frecuencias, audio de dispositivo/proceso, captura de ventanas y regiones propias.
- API local con consentimiento ligado al proceso: permanente, sesión del motor, temporal o rechazado. Los subperfiles externos están separados de los del usuario; un grupo abre un selector de subperfiles al lado.
- Plugins con reserva de teclas, listas permitidas por perfil y horarios. Fotogramas parciales y mezcla por tecla.
- Catálogos sin conexión en inglés, español, coreano, chino simplificado y ruso; temas AMOLED/claro. Icono y dibujo esquemático propios.
- Detección por descriptor, leyendas españolas/inglesas/rusas, layouts personalizados validados para vista previa y motor sin dependencias de transporte. La proyección de emisores fijos es una herramienta para adaptadores, **no** una declaración de soporte físico.
- Puente opcional para Claude Code, consola de desarrollo y pruebas de software. La edición de macros está oculta en esta versión.

## Compilar

Windows x64, Rust 1.88+/MSVC, compilador de shaders del Windows SDK, compilador .NET Framework 4.8 y Python 3.11+. Sin navegador integrado, instalación como administrador ni servicio de pago.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build.ps1 -Release
cargo test --workspace --locked --release
cargo clippy --workspace --locked --release -- -D warnings
python scripts/check_publication.py
python scripts/check_locales.py
python scripts/package.py --portable dist/KBestboard-1.2.0
```

GitHub Actions compila y prueba en pull requests y `main`. Una etiqueta coincidente `v1.2.0` publica la primera versión tras superar las comprobaciones. Builds y datos personales quedan excluidos. El ZIP de fuentes utiliza la lista de archivos versionados de Git.

Consulta [efectos](EFFECTS.md), [API](API.md), [adaptadores](ADAPTERS.md), [idiomas](LOCALIZATION.md), [seguridad](SECURITY.md) y [desarrollo](DEVELOPMENT.md). Actualiza inglés y español juntos; regla persistente en [AGENTS.md](../../AGENTS.md).

Licencia MIT: uso, modificación y redistribución libres conservando atribución. Proyecto dirigido por una persona y asistido por IA; [CREDITS.md](../../CREDITS.md) distingue al propietario, OpenAI Codex y Anthropic Claude sin inventar porcentajes. Sin afiliación ni respaldo del fabricante.
