# Localización

Los catálogos `locales/en.json`, `es.json`, `ko.json`, `zh-CN.json`, `ru.json` se integran en el ejecutable. La interfaz funciona sin red; nunca envía nombres de perfiles/aplicaciones ni rutas a un servicio de traducción. `settings.language` guarda el idioma; inglés es predeterminado/respaldo. Las leyendas se eligen aparte.

El editor importado usa frases españolas como claves estables. `I18n.T` traduce frases/fragmentos, `Ui.Text`/`Ui.Button` el texto y las plantillas de combo la presentación sin modificar IDs seleccionados. Identificadores de protocolo, rutas, números y contenido del usuario deben permanecer iguales. Añade textos nuevos a los cinco catálogos. `I18n.Preserve` protege contenido del usuario que coincida con una clave.

Los catálogos iniciales incluyen borradores asistidos por traducción automática y requieren revisión comunitaria. Revisa signos, variables, términos técnicos, ajuste de líneas y consentimiento; no son certificación lingüística. No se traduce durante compilación/arranque. `python scripts/check_locales.py` valida cobertura y paridad de claves.

La documentación tiene archivos correspondientes en `docs/en/` y `docs/es/`. Actualiza ambos juntos, con ejemplos y estado de compatibilidad. `AGENTS.md` conserva esa regla; `scripts/check_publication.py` comprueba pares antes de publicar.

El nombre KBestboard y los ejecutables no cambian entre idiomas. El comprobador rechaza su traducción y las variables de formato alteradas. Iluminación, color de capa, fuente de captura y entrada/salida tienen correcciones de contexto en lugar de traducciones literales.
