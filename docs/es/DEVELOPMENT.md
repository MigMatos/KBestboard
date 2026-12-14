# Desarrollo y publicación

## Flujo local

Windows x64 requiere Rust/MSVC 1.88+, `fxc.exe` de Windows SDK, compilador .NET Framework 4.8 y Python 3.11+. El motor puede usarse/probarse por separado en otros sistemas. Ejecuta `scripts/build.ps1 -Release`; `-Offline` sólo con dependencias en caché. El script genera el icono propio, compila el shader e integra cinco catálogos. Los generados quedan ignorados.

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked --release
cargo clippy --workspace --locked --release -- -D warnings
python scripts/check_locales.py
python scripts/check_publication.py
python tests/integration.py --host dist/KBestboard-1.2.0/kbestboard-host.exe --output test-output/local
python tests/api_v11.py --host dist/KBestboard-1.2.0/kbestboard-host.exe
python tests/portability.py --host dist/KBestboard-1.2.0/kbestboard-host.exe
```

Los fixtures usan `--no-lighting`, canal propio y datos temporales. `--test-signals` permite colas de consentimiento/teclas **sólo con salida física deshabilitada**; no es vía de acceso de producción. Captura requiere escritorio local interactivo y ventana determinista, no imágenes de apps privadas. La calibración física no es una regresión de software.

## Documentación y privacidad

Los manuales van emparejados en `docs/en` y `docs/es`; actualiza ambos. `AGENTS.md` conserva la regla. Mantén las cinco listas de claves alineadas. Ajustes personales, asistentes, credenciales, capturas, paquetes descargados y builds históricas quedan en carpetas privadas ignoradas.

Añade a Git sólo fuentes revisadas. El ZIP fuente se obtiene de `git ls-files` y se revisa; el portable permite binarios, ejemplos/manuales públicos, atribución y configuración segura. No se sube el workspace recursivamente. No se incluyen productos de compilación, archivos originales del fabricante ni ajustes del usuario en el primer commit.

## GitHub Actions

Pull requests y `main` compilan/prueban sin escritura. Una etiqueta `v<versión del workspace>` activa un job separado de release cuando pasa la compilación. Acciones fijadas por SHA completo, sin credenciales persistentes en checkout; sólo release recibe `contents:write`. Se publican ZIP portable, fuentes versionadas y SHA-256.

Para actualizar, cambia versión/rutas, notas y ambos manuales juntos. Envía la etiqueta correspondiente tras validar fuentes/privacidad. No llames compilación de Actions a una local: la procedencia del artefacto debe corresponder al job real.
