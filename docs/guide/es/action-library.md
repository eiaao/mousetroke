---
title: "Biblioteca de acciones"
description: "Elige acciones listas para usar, configura sus parámetros y consulta el catálogo completo para Windows y Mac."
order: 5.5
---

# Biblioteca de acciones

**Linux** — pactl ajusta por separado cada flujo de reproducción del proceso de la ventana de destino o de la aplicación elegida entre 0 y 100 %. Se omiten coincidencias dudosas. Es posible que no se detecten procesos de audio independientes.

Las acciones predefinidas describen lo que quieres hacer, como cerrar una pestaña o centrar una ventana. Mousetroke guarda su ID y sus parámetros y elige la implementación de Windows o Mac al ejecutarlas. Los atajos de navegador y editor siguen dependiendo de que la aplicación receptora los admita.

## Elegir una acción

1. Crea o selecciona un gesto y haz clic en **Elegir acción**, o en **Cambiar** si ya tiene una acción.
2. Busca por nombre, descripción, alias o escritura del atajo, como `ctrl+w` en Windows o `cmd+w` / `⌘w` en Mac. La búsqueda abarca todas las categorías. Sin buscar, puedes explorar **Frecuentes**, **Navegador**, **Edición**, **Texto**, **Ventanas**, **Escritorio y sistema**, **Capturas**, **Multimedia**, **Abrir**, **Diversión**, **Mousetroke** o **Avanzadas**.
3. Elige un resultado. Las acciones con parámetros abren un formulario: introduce texto, elige un formato de fecha o un servicio de búsqueda, o indica una URL, un archivo, una carpeta o una aplicación. Haz clic en **Usar esta acción** para confirmar. Las acciones no disponibles están desactivadas e indican la limitación de plataforma; la categoría **Capturas** solo muestra las disponibles.
4. Prueba el gesto fuera de la configuración. Si el nombre del gesto está vacío, adopta el de la acción seleccionada. Los elementos de menú usan el mismo selector.

Al abrir el selector, el foco se sitúa en el campo de búsqueda. Usa las flechas arriba y abajo para recorrer los resultados disponibles y Enter para elegir. Esc cierra primero el formulario de parámetros y después el selector. En los campos de texto de varias líneas, Ctrl+Enter o Command+Enter confirma el formulario.

**Convertir en acción avanzada** sustituye una acción predefinida por sus teclas, operación de ventana, URL, aplicación, comando o tecla del sistema editables para la plataforma actual. La confirmación explica que la conversión es irreversible: el resultado deja de seguir los valores predeterminados de plataforma o idioma. Las acciones nativas de distribución de ventanas, energía, texto literal, fecha y hora, copia sin formato, pausa y configuración conservan su forma predefinida; sus tarjetas explican por qué no se pueden convertir. **Enviar un atajo…**, arriba del selector, graba una combinación de teclas en el momento; la categoría **Avanzadas**, al final de la lista, ofrece comandos, Lua y menús. La [referencia de acciones avanzadas](actions.md) también explica los editores existentes.

## Texto, ventanas y energía

- **Insertar texto** escribe el texto literalmente, incluidos espacios, saltos de línea, caracteres chinos, emoji y caracteres como `^+#{ENTER}`. **Pegar y restaurar portapapeles** es el método predeterminado: usa temporalmente el portapapeles y restaura su **texto** anterior tras una breve espera. Si contiene imágenes, HTML, listas de archivos u otros datos no textuales, o no se puede comprobar, el texto se escribe directamente sin modificar el portapapeles. `paste_delay_ms` solo aparece con `paste`: la interfaz permite 50–5000 ms y el valor predeterminado es 150 ms. **Escribir caracteres** introduce Unicode sin usar el portapapeles. Ambos métodos envían la entrada a la aplicación que recibe el teclado.
- **Insertar fecha y hora** usa el reloj local del sistema y el método de salida elegido. Los formatos incluyen fecha ISO, fecha china, fecha de EE. UU., hora y fecha con hora. Un patrón personalizado admite `YYYY`, `MM`, `DD`, `HH`, `mm` y `ss`, distinguiendo mayúsculas y minúsculas. Los demás caracteres se escriben literalmente; las comillas simples protegen texto literal y `''` inserta una comilla. Por ejemplo, `YYYY-MM-DD HH:mm:ss` genera una marca de tiempo. Se rechazan las comillas sin cerrar.
- **Copiar selección sin formato** envía Ctrl+C / Command+C, espera hasta 500 ms a que cambie la versión del portapapeles y después sustituye el contenido copiado por su texto sin formato. Si la copia no termina o no contiene texto, muestra un error y conserva el contenido del portapapeles. Selecciona texto y mantén esa aplicación enfocada antes de usarla.
- Las acciones de distribución usan el mismo objetivo del gesto que las demás acciones de ventana: la ventana que está bajo el cursor cuando empieza el gesto. Windows usa la colocación nativa de ventanas; Mac usa Accesibilidad y el área útil de la pantalla. Los tamaños mínimos y las restricciones de cada aplicación pueden impedir ocupar exactamente media pantalla. Sal primero de la pantalla completa nativa de Mac. **Mover a la siguiente pantalla** recorre las pantallas en un orden estable, conserva la posición relativa y la maximización, y no hace nada si solo hay una pantalla.
- **Apagar pantalla** permite volver a encender las pantallas con una entrada. **Suspender** solicita la suspensión normal del sistema, que la cuenta o las políticas del sistema pueden impedir. Si falla una acción nativa, se escribe una línea de registro y aparece un breve mensaje en pantalla. **Pausar / reanudar gestos** usa el mismo estado de pausa que la bandeja y el atajo; utiliza cualquiera de ellos para reanudar los gestos pausados. **Abrir ajustes** abre la ventana de configuración habitual.

## Captura, reconocer texto y fijar en la pantalla

Las cuatro acciones están disponibles en Windows y en macOS 14 o posterior. «Capturar y anotar» congela toda la pantalla; tras seleccionar un área o hacer clic en una ventana puedes anotar, tomar colores y luego copiar o guardar como PNG. «Capturar y reconocer texto» lee el texto de un área y «Capturar y enviar a la IA» envía la captura al modelo que hayas configurado para que la explique, la resuma, la traduzca o extraiga una tabla. Todas pueden usar el área que dibujes con un gesto: dibuja un círculo o un recuadro y, al soltar, su marco exterior pasa a ser la selección. Si el área es demasiado pequeña, la seleccionas tú mismo. Para reconocer texto también puedes elegir «Ajustar antes», y las cuatro se pueden configurar para seleccionar siempre a mano. «Capturar y fijar en la pantalla» fija por defecto en su sitio el área dibujada por el gesto, sin abrir la vista de captura; si el área es demasiado pequeña o el activador no dibuja un trazo, la seleccionas tú mismo y se fija al soltar el ratón.

**Linux** · [Capturar y anotar](actions.md) · `kde-spectacle` + `kdialog` — Las imágenes se copian en PNG. WASD ajusta el punto de muestreo del color. Ctrl+T reconoce y copia localmente el texto de la imagen anotada; el texto que ocultaste no se reconoce.

**Windows · macOS 14+ · Linux** · Controles de la pantalla de captura:

| Para hacer | Acción |
|---|---|
| Seleccionar | Arrastra para seleccionar un área o haz clic para elegir la ventana bajo el ratón; arrastra un borde o una esquina para ajustar y usa las flechas para afinar (Ctrl para ampliar, Shift para reducir); Ctrl+A selecciona el monitor actual, R restaura la última selección; WASD mueve el cursor 1 píxel. Una vez dibujadas las anotaciones, la selección ya no se puede arrastrar ni afinar; ajústala antes de anotar. Ctrl+A o R siguen cambiando la selección y descartan las anotaciones |
| Anotar | Elige Rectángulo, Elipse, Flecha, Lápiz, Resaltador, Texto, Mosaico o Desenfoque en la barra de herramientas; mantén Shift para dibujar un cuadrado, un círculo o una flecha en pasos de 45°; la rueda cambia el grosor y el color se elige en el panel |
| Modificar anotaciones | Sin herramienta seleccionada, haz clic en un rectángulo, una elipse o una flecha para seleccionarlo; luego arrástralo, cambia su tamaño con los tiradores, cambia su color y grosor, o pulsa Delete para eliminarlo; con la herramienta Texto, haz clic en un texto existente para seguir editándolo, o mantén pulsado y arrastra para moverlo |
| Deshacer, rehacer | Ctrl+Z, Ctrl+Y |
| Copiar | Enter, Ctrl+C o doble clic en la selección; el portapapeles recibe a la vez un mapa de bits y un PNG. Si la pantalla se abrió con la acción «Capturar y reconocer texto», estas teclas reconocen el texto en su lugar |
| Guardar | Ctrl+S para guardar como; Ctrl+Shift+S para guardar rápido en la carpeta definida en la acción, o en «Imágenes\Mousetroke» si está vacía |
| Reconocer texto | Ctrl+T o «Reconocer texto» en la barra de herramientas |
| Fijar en la pantalla | (Windows · macOS 14+) F3 o la chincheta de la barra de herramientas |
| Tomar un color | La lupa aparece automáticamente al seleccionar; al anotar, Alt la muestra u oculta; C copia el color bajo el ratón y Shift alterna entre hexadecimal y RGB |
| Salir | Esc; el clic derecho retrocede un nivel cada vez: descartar lo que se está dibujando, deseleccionar, soltar la herramienta, cancelar la selección y, por último, salir |

**Windows** · Motores de «Reconocer texto»:

- **Automático**: usa WeChat cuando el componente de OCR del WeChat local está disponible, y cambia al motor integrado en Windows si falla el reconocimiento de WeChat.
- **Integrado en Windows**: usa el reconocimiento de texto del sistema, que requiere tener instalado el idioma correspondiente. Si falta, añade un idioma en Configuración de Windows, en «Hora e idioma > Idioma y región».
- **WeChat**: llama al componente de OCR del WeChat 4.x instalado en este equipo. Primero hay que usar una vez «Extraer texto» sobre una imagen en WeChat para descargar el componente. Mousetroke no incluye ningún archivo de WeChat; tras una actualización de WeChat puede dejar de funcionar durante un tiempo, y entonces «Automático» cambia al motor integrado en Windows.
- **Modelo de IA**: envía la captura al servicio que hayas configurado. Solo se sube si eliges este motor; «Automático» nunca lo usa. La imagen se comprime antes y, si seleccionaste el área a mano, se envía la imagen con las anotaciones.

Por defecto, el resultado aparece en un pequeño panel junto a la selección, donde puedes seleccionar texto, copiar, traducir o buscar. Si «Tras reconocer» está en «Copiar directamente», va al portapapeles sin mostrar el panel; las acciones de reconocimiento creadas antes de esta versión siguen copiando directamente. Si el motor es «Modelo de IA» y el modelo puede traducir, se usa primero y la traducción queda en el panel; si no, se abre en el navegador el servicio de traducción elegido. Si añades anotaciones, WeChat y Windows reconocen el texto de la imagen anotada. El texto que ocultaste no se reconoce. Si no se encuentra texto o el motor no está disponible, el portapapeles no cambia y solo aparece un aviso. Ni la imagen ni el texto reconocido se escriben en el registro.

En Mac, Automático y WeChat usan el reconocimiento integrado. El reconocimiento y las consultas con IA comparten proveedor y guardan la clave en el llavero de macOS. Al elegir IA se envía la captura del área al servicio configurado. Las búsquedas y la traducción web envían el texto al sitio elegido. El reconocimiento requiere permiso de grabación de pantalla, porque para reconocer texto primero se captura la pantalla. macOS lo pide la primera vez que se usa. Después de permitirlo, basta con rodear el texto otra vez; no hace falta reiniciar. Sin permiso no se captura ni se lee nada. Al seleccionar tú mismo el área, pulsa Intro, haz doble clic o usa el botón de reconocer texto para empezar; ajusta con las flechas (mantén ⌥ para ampliar y ⇧ para reducir), ⌘A selecciona toda la pantalla y Esc sale. En Mac, pulsa ⌘C para copiar la imagen fijada. Ajusta la opacidad con ⌘ y la rueda o con el regulador del menú contextual. Si F3 abre Mission Control, pulsa Fn+F3.

Una imagen fijada se queda donde estaba la captura y permanece después de cerrar la pantalla de captura; puedes fijar varias a la vez. Arrastra para mover, arrastra un borde o una esquina o usa la rueda para ampliar o reducir, Ctrl+rueda para cambiar la opacidad, doble clic o Esc para cerrar y Ctrl+C para copiar; el menú contextual también ofrece Guardar como, Reconocer texto y Tamaño real. Para mostrar solo una parte de la imagen, mantén pulsada Shift mientras arrastras un borde o una esquina, o elige Ajustar área visible en el menú contextual y luego arrastra; pulsa Enter o Esc o haz clic fuera de la imagen para terminar. El original se conserva: arrastra hacia fuera para recuperarlo o elige Mostrar imagen completa en el menú contextual. Copiar, Guardar como y Reconocer texto usan solo la parte visible.

### Capturar y enviar a la IA

- **Configuración**: la primera vez, elige proveedor y modelo, escribe la clave de API y haz la prueba para guardar. «Capturar y enviar a la IA» y el reconocimiento de texto con el modelo de IA comparten esta configuración. La clave se guarda cifrada en este equipo y nunca se incluye al exportar o sincronizar los ajustes.
- **Qué debe hacer**: elige explicar, resumir, traducir, extraer una tabla o resolver, o escríbelo con tus palabras en «Instrucciones».
- En Mac, el panel muestra el formato Markdown y «Copiar» conserva la respuesta original.
- **Windows** · **Resultado**: el panel muestra una miniatura de la captura y después la respuesta. Haz clic en la miniatura para ampliarla en el panel; otro clic o Esc la reduce. El Markdown se muestra con formato y **Copiar** te da el texto original del modelo; solo las tablas se copian de forma que puedas pegarlas en Excel. Si no te convence, pulsa **Regenerar** o escribe antes una petición adicional. Consulta los resultados anteriores con **‹ 2/3 ›**, arriba a la derecha; se descartan al cerrar el panel. Puedes arrastrar el panel desde cualquier zona vacía y se queda donde lo dejes.
- **Imagen**: se comprime automáticamente antes de enviarla, con 2560 píxeles como máximo en el lado largo. Se envía en cuanto terminas de seleccionar, sin ningún paso para anotar o pixelar, así que no incluyas contenido confidencial.
- **Adónde va**: la captura y la petición van directamente al proveedor o la dirección que configuraste, sin pasar por ningún servidor de Mousetroke. Con un servicio de este equipo, como Ollama, la captura solo se envía a ese servicio; si eliges un modelo en la nube, el servicio la reenvía. El coste y el uso de los datos dependen del proveedor; compruébalo antes de enviar algo confidencial.

## Catálogo

Las tablas siguientes se generan a partir del registro e incluyen las 118 entradas. ✓ indica que la acción está implementada en esa plataforma; su disponibilidad sigue dependiendo de la aplicación, el hardware y los permisos necesarios.

<!-- action-library:generated:start -->

### Navegador

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Atrás<br>`browser.back` | Disponible en navegadores web. | — | ✓ | ✓ |
| Adelante<br>`browser.forward` | Disponible en navegadores web. | — | ✓ | ✓ |
| Actualizar<br>`browser.reload` | Disponible en navegadores web. | — | ✓ | ✓ |
| Recargar sin caché<br>`browser.hard_reload` | Disponible en navegadores web. | — | ✓ | ✓ |
| Nueva pestaña<br>`browser.new_tab` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Cerrar pestaña<br>`browser.close_tab` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Reabrir pestaña cerrada<br>`browser.reopen_tab` | Disponible en navegadores web. | — | ✓ | ✓ |
| Pestaña anterior<br>`browser.prev_tab` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Pestaña siguiente<br>`browser.next_tab` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Nueva ventana<br>`browser.new_window` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Nueva ventana privada<br>`browser.private_window` | Chrome, Edge y Safari; Firefox usa otro atajo. | — | ✓ | ✓ |
| Ir a la barra de direcciones<br>`browser.address_bar` | Disponible en navegadores web. | — | ✓ | ✓ |
| Buscar en la página<br>`browser.find` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Añadir página a favoritos<br>`browser.bookmark` | Disponible en navegadores web. | — | ✓ | ✓ |
| Acercar<br>`view.zoom_in` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Alejar<br>`view.zoom_out` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Restablecer zoom<br>`view.zoom_reset` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |

### Edición

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Ir arriba<br>`view.top` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Ir abajo<br>`view.bottom` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Subir una página<br>`view.page_up` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Bajar una página<br>`view.page_down` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Copiar<br>`edit.copy` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Cortar<br>`edit.cut` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Pegar<br>`edit.paste` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Pegar y Entrar<br>`edit.paste_enter` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Pegar como texto sin formato<br>`edit.paste_plain` | Apps con pegado sin formato; el atajo depende de la app. | — | ✓ | ✓ |
| Seleccionar todo<br>`edit.select_all` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Deshacer<br>`edit.undo` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Rehacer<br>`edit.redo` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Guardar<br>`edit.save` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Entrar<br>`key.enter` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Retroceso<br>`key.backspace` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Suprimir<br>`key.delete` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Cancelar (Esc)<br>`key.escape` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |
| Pantalla completa<br>`view.fullscreen` | Navegadores, editores y otras apps que admiten este atajo. | — | ✓ | ✓ |

### Texto

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Insertar texto<br>`text.type` | Campos de texto; por defecto pega y restaura el portapapeles. | Texto (`text`): obligatorio<br>Método de entrada (`method`): Pegar y restaurar portapapeles (`paste`) / Escribir caracteres (`type`); predeterminado: Pegar y restaurar portapapeles<br>Espera tras pegar (ms) (`paste_delay_ms`): predeterminado: `150`; solo si Método de entrada es Pegar y restaurar portapapeles | ✓ | ✓ |
| Insertar fecha y hora<br>`text.datetime` | Campos de texto; usa la fecha y hora locales. | Formato de fecha y hora (`format`): 2026-10-24 (`date_iso`) / 2026年10月24日 (`date_local`) / 10/24/2026 (`date_us`) / 14:30 (`time`) / 2026-10-24 14:30 (`datetime`) / Personalizado (`custom`); predeterminado: 2026-10-24<br>Formato personalizado (`custom_format`): predeterminado: `YYYY-MM-DD`; solo si Formato de fecha y hora es Personalizado<br>Método de entrada (`method`): Pegar y restaurar portapapeles (`paste`) / Escribir caracteres (`type`); predeterminado: Pegar y restaurar portapapeles<br>Espera tras pegar (ms) (`paste_delay_ms`): predeterminado: `150`; solo si Método de entrada es Pegar y restaurar portapapeles | ✓ | ✓ |
| Buscar en la web<br>`text.search` | Usa el navegador predeterminado; selecciona texto en la app actual. Si es una URL, se abre directamente. | Buscador (`engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`) / Personalizado (`custom`); Baidu con la interfaz en chino simplificado; Google en los demás idiomas<br>URL personalizada (`url`): predeterminado: `https://www.google.com/search?q=%MS_SELECTED_TEXT%`; solo si Buscador es Personalizado | ✓ | ✓ |
| Traducir texto seleccionado<br>`text.translate` | Usa el navegador predeterminado; selecciona texto en la app actual. | Servicio de traducción (`service`): Traductor de Google (`google`) / DeepL (`deepl`) / Traductor de Bing (`bing`); predeterminado: Traductor de Google<br>Idioma de destino (`target_language`): Usar idioma de la interfaz (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); predeterminado: Usar idioma de la interfaz | ✓ | ✓ |
| Abrir URL seleccionada<br>`text.open_selected_url` | Usa el navegador predeterminado; selecciona texto en la app actual. | — | ✓ | ✓ |
| Copiar selección sin formato<br>`text.copy_plain` | Apps que copian texto; elimina el formato del portapapeles. | — | ✓ | ✓ |

### Ventanas

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Minimizar<br>`window.minimize` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Maximizar / restaurar<br>`window.toggle_maximize` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Maximizar<br>`window.maximize` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Restaurar<br>`window.restore` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Cerrar ventana<br>`window.close` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Salir de la aplicación<br>`app.quit` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓ |
| Terminar proceso<br>`app.kill` | Fuerza el cierre de la app objetivo; se perderá lo no guardado. | — | ✓ | ✓ |
| Siempre encima<br>`window.toggle_topmost` | Alternar siempre visible en la ventana objetivo. | — | ✓ | macOS no permite mantener encima las ventanas de otras apps |
| Ajustar a la mitad izquierda<br>`window.snap_left` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Ajustar a la mitad derecha<br>`window.snap_right` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Centrar ventana<br>`window.center` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Mover a la siguiente pantalla<br>`window.next_monitor` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Mover a la pantalla anterior<br>`window.prev_monitor` | Se aplica a la ventana objetivo del gesto. | — | ✓ | ✓<br>Requiere permiso de Accesibilidad. |
| Ocultar aplicación actual<br>`app.hide` | Ocultar la aplicación actual. | — | Esta acción solo es compatible con macOS. | ✓ |

### Escritorio y sistema

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Cambiar de aplicación<br>`desktop.switch_app` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Vista de tareas / Mission Control<br>`desktop.task_view` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Mostrar el escritorio<br>`desktop.show` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Escritorio virtual anterior<br>`desktop.prev` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Escritorio virtual siguiente<br>`desktop.next` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Menú Inicio / Spotlight<br>`desktop.launcher` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Abrir gestor de archivos<br>`desktop.files` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Historial del portapapeles<br>`desktop.clipboard_history` | Abrir el historial del portapapeles. | — | ✓ | Esta acción aún no está disponible. |
| Emojis y símbolos<br>`desktop.emoji` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Centro de notificaciones<br>`desktop.notifications` | Abrir el Centro de notificaciones. | — | ✓ | Esta acción solo es compatible con Windows. |
| Bloquear pantalla<br>`system.lock` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Administrador de tareas / Monitor de Actividad<br>`system.task_manager` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Diálogo de salida forzada<br>`system.force_quit_dialog` | Abrir el diálogo Forzar salida. | — | Esta acción solo es compatible con macOS. | ✓ |
| Configuración del sistema<br>`system.settings` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Calculadora<br>`system.calculator` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Apagar pantalla<br>`system.display_off` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |
| Suspender<br>`system.sleep` | Acción del sistema; depende en parte de sus atajos configurados. | — | ✓ | ✓ |

### Capturas

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Capturar y anotar<br>`capture.snip` | Selecciona un área o ventana, dibuja, pixela o toma colores y luego copia o guarda. | Área que capturar (`selection`): Seleccionar (`snip_manual`) / Área del gesto (`snip_gesture`); predeterminado: Seleccionar<br>Tras capturar (`result`): Anotar (`snip_edit`) / Copiar directamente (`snip_copy`); predeterminado: Anotar<br>Carpeta de guardado rápido (`folder`): opcional; solo si Tras capturar es Anotar | ✓ | ✓<br>La grabación de pantalla permite capturar la zona seleccionada. El reconocimiento integrado es local. Solo al elegir la IA se envía la captura de esa zona al servicio configurado. No hace falta reiniciar. |
| Capturar y fijar en la pantalla<br>`capture.pin` | La captura se queda encima de las demás ventanas para consultarla. | Área que capturar (`selection`): Área del gesto (`pin_gesture`) / Seleccionar (`snip_manual`); predeterminado: Área del gesto | ✓ | ✓<br>La grabación de pantalla permite capturar la zona seleccionada. El reconocimiento integrado es local. Solo al elegir la IA se envía la captura de esa zona al servicio configurado. No hace falta reiniciar. |
| Capturar y reconocer texto<br>`capture.ocr` | Lee el texto de imágenes y vídeos para copiarlo, traducirlo o buscarlo. | Área que leer (`selection`): Área del gesto (`ocr_gesture`) / Ajustar antes (`snip_gesture`) / Seleccionar (`snip_manual`); predeterminado: Área del gesto<br>Tras reconocer (`result`): Mostrar panel (`ocr_panel`) / Copiar directamente (`ocr_copy`); predeterminado: Mostrar panel<br>Motor de OCR (`engine`): Automático (`ocr_auto`) / WeChat (`ocr_wechat`) / Integrado en Windows (`ocr_system`) / Modelo de IA (`ocr_llm`); predeterminado: Automático<br>Servicio de traducción (`service`): Traductor de Google (`google`) / DeepL (`deepl`) / Traductor de Bing (`bing`); predeterminado: Traductor de Google; solo si Tras reconocer es Mostrar panel<br>Idioma de destino (`target_language`): Usar idioma de la interfaz (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); predeterminado: Usar idioma de la interfaz; solo si Tras reconocer es Mostrar panel<br>Buscador (`search_engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`); Baidu con la interfaz en chino simplificado; Google en los demás idiomas; solo si Tras reconocer es Mostrar panel | ✓ | ✓<br>Requiere permiso de grabación de pantalla, porque para reconocer texto primero se captura la pantalla. macOS lo pide la primera vez que se usa. Después de permitirlo, basta con rodear el texto otra vez; no hace falta reiniciar. Sin permiso no se captura ni se lee nada. |
| Capturar y enviar a la IA<br>`capture.llm` | Pide a un modelo de IA que explique, resuma, traduzca o extraiga una tabla. | Qué debe hacer (`task`): Explicar (`llm_explain`) / Resumir (`llm_summarize`) / Traducir (`llm_translate`) / Extraer tabla (`llm_table`) / Resolver (`llm_solve`); predeterminado: Explicar<br>Instrucciones (`prompt`): opcional<br>Área que capturar (`selection`): Área del gesto (`snip_gesture`) / Seleccionar (`snip_manual`); predeterminado: Área del gesto<br>Al terminar (`result`): Mostrar panel (`ocr_panel`) / Copiar directamente (`ocr_copy`); predeterminado: Mostrar panel | ✓ | ✓<br>Requiere permiso de grabación de pantalla, porque para reconocer texto primero se captura la pantalla. macOS lo pide la primera vez que se usa. Después de permitirlo, basta con rodear el texto otra vez; no hace falta reiniciar. Sin permiso no se captura ni se lee nada. |
| Captura del sistema<br>`capture.region` | Selecciona un área con la herramienta del sistema. | — | ✓ | ✓ |
| Captura del sistema a pantalla completa<br>`capture.screen` | Guarda toda la pantalla como imagen, sin seleccionar nada. | — | ✓ | ✓ |
| Abrir la herramienta de captura del sistema<br>`capture.tool` | Para capturas con retardo y grabación de pantalla. | — | ✓<br>La grabación requiere Windows 11. | ✓ |

### Multimedia

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Reproducir / pausar<br>`media.play_pause` | Teclas multimedia del sistema; requieren un reproductor compatible. | — | ✓ | ✓ |
| Pista anterior<br>`media.previous` | Teclas multimedia del sistema; requieren un reproductor compatible. | — | ✓ | ✓ |
| Pista siguiente<br>`media.next` | Teclas multimedia del sistema; requieren un reproductor compatible. | — | ✓ | ✓ |
| Subir volumen<br>`media.volume_up` | Teclas multimedia del sistema; requieren un reproductor compatible. | Paso por acción (%) (`step`): predeterminado: `2` | ✓ | ✓ |
| Bajar volumen<br>`media.volume_down` | Teclas multimedia del sistema; requieren un reproductor compatible. | Paso por acción (%) (`step`): predeterminado: `2` | ✓ | ✓ |
| Silenciar<br>`media.mute` | Teclas multimedia del sistema; requieren un reproductor compatible. | — | ✓ | ✓ |
| Fijar volumen<br>`media.set_volume` | Ajusta el volumen de salida del sistema a un valor fijo. | Volumen (%) (`level`): predeterminado: `50` | ✓ | ✓ |
| Más brillo<br>`display.brightness_up` | Brillo del sistema; depende de la pantalla y sus controladores. | Paso por acción (%) (`step`): predeterminado: `10` | ✓ | ✓ |
| Menos brillo<br>`display.brightness_down` | Brillo del sistema; depende de la pantalla y sus controladores. | Paso por acción (%) (`step`): predeterminado: `10` | ✓ | ✓ |
| Más contraste<br>`display.contrast_up` | Sube el contraste de la pantalla donde está el ratón; solo funciona con pantallas externas compatibles con DDC/CI, no con la pantalla integrada del portátil. | Paso por acción (%) (`step`): predeterminado: `10` | ✓ | Esta acción solo es compatible con Windows. |
| Menos contraste<br>`display.contrast_down` | Baja el contraste de la pantalla donde está el ratón; solo funciona con pantallas externas compatibles con DDC/CI, no con la pantalla integrada del portátil. | Paso por acción (%) (`step`): predeterminado: `10` | ✓ | Esta acción solo es compatible con Windows. |
| Subir volumen de aplicación<br>`media.app_volume_up` | Sube el volumen propio de una aplicación (su entrada en el mezclador de volumen) sin cambiar el volumen del sistema. Puede actuar sobre la aplicación del gesto o sobre una aplicación concreta que suene en segundo plano. | Qué aplicación (`target`): Aplicación del gesto (`current_app`) / Aplicación elegida (`chosen_app`); predeterminado: Aplicación del gesto<br>Aplicación (`app`): obligatorio; solo si Qué aplicación es Aplicación elegida<br>Paso por acción (%) (`step`): predeterminado: `10` | ✓ | Esta acción aún no está disponible. |
| Bajar volumen de aplicación<br>`media.app_volume_down` | Baja el volumen propio de una aplicación (su entrada en el mezclador de volumen) sin cambiar el volumen del sistema. Puede actuar sobre la aplicación del gesto o sobre una aplicación concreta que suene en segundo plano. | Qué aplicación (`target`): Aplicación del gesto (`current_app`) / Aplicación elegida (`chosen_app`); predeterminado: Aplicación del gesto<br>Aplicación (`app`): obligatorio; solo si Qué aplicación es Aplicación elegida<br>Paso por acción (%) (`step`): predeterminado: `10` | ✓ | Esta acción aún no está disponible. |
| Fijar volumen de aplicación<br>`media.app_set_volume` | Fija el volumen propio de una aplicación en un valor concreto sin cambiar el volumen del sistema. | Qué aplicación (`target`): Aplicación del gesto (`current_app`) / Aplicación elegida (`chosen_app`); predeterminado: Aplicación del gesto<br>Aplicación (`app`): obligatorio; solo si Qué aplicación es Aplicación elegida<br>Volumen (%) (`level`): predeterminado: `50` | ✓ | Esta acción aún no está disponible. |
| Silenciar/activar aplicación<br>`media.app_mute` | Silencia una aplicación; al ejecutarlo de nuevo se reactiva el sonido. No afecta a las demás aplicaciones. | Qué aplicación (`target`): Aplicación del gesto (`current_app`) / Aplicación elegida (`chosen_app`); predeterminado: Aplicación del gesto<br>Aplicación (`app`): obligatorio; solo si Qué aplicación es Aplicación elegida | ✓ | Esta acción solo es compatible con Windows. |
| Subir volumen del micrófono<br>`media.mic_volume_up` | Sube el volumen del dispositivo de grabación predeterminado del sistema. | Paso por acción (%) (`step`): predeterminado: `10` | ✓ | ✓ |
| Bajar volumen del micrófono<br>`media.mic_volume_down` | Baja el volumen del dispositivo de grabación predeterminado del sistema. | Paso por acción (%) (`step`): predeterminado: `10` | ✓ | ✓ |
| Fijar volumen del micrófono<br>`media.mic_set_volume` | Fija el volumen del dispositivo de grabación predeterminado del sistema en un valor concreto. | Volumen (%) (`level`): predeterminado: `50` | ✓ | ✓ |
| Silenciar/activar micrófono<br>`media.mic_mute` | Silencia el micrófono; al ejecutarlo de nuevo se reactiva. | Al reactivar, restaurar a (%) (`restore`): predeterminado: `50` | ✓<br>Windows usa el interruptor de silencio del micrófono del sistema y no cambia el volumen, por lo que no se usa el valor de restauración de abajo. | ✓<br>Si el dispositivo de entrada tiene su propio interruptor de silencio, se alterna y el volumen no cambia. En dispositivos sin él, al silenciar se baja el volumen de entrada a 0 y se recuerda el volumen anterior, y al reactivar se restaura; si no hay ningún volumen recordado (por ejemplo, si se reinició Mousetroke), se restaura al valor indicado abajo. |

### Abrir

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Abrir sitio web<br>`open.website` | Abre la URL indicada en el navegador predeterminado. | URL (`url`): predeterminado: `https://mousetroke.com/` | ✓ | ✓ |
| Abrir carpeta<br>`open.folder` | Abre la ruta indicada con la app predeterminada del sistema. | Ruta (`path`): obligatorio | ✓ | ✓ |
| Abrir archivo<br>`open.file` | Abre la ruta indicada con la app predeterminada del sistema. | Ruta (`path`): obligatorio | ✓ | ✓ |
| Abrir o cambiar a aplicación<br>`open.app` | Abre la app o activa su ventana existente. | Aplicación (`app`): obligatorio<br>Ejecutar como administrador (`elevate`): predeterminado: `false`; solo Windows; si se activa, siempre inicia una nueva instancia como administrador en lugar de cambiar a una ventana abierta | ✓ | ✓ |

### Diversión

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Fuegos artificiales<br>`fun.fireworks` | Lanza fuegos artificiales en la pantalla del cursor, unos 4 segundos. | — | ✓ | ✓ |
| Confeti<br>`fun.confetti` | Chorros de confeti desde las dos esquinas inferiores, unos 4 segundos. | — | ✓ | ✓ |
| Lanzar una bomba<br>`fun.bomb` | Lanza una bomba que hace estallar la pantalla, unos 5 segundos. | — | ✓ | ✓<br>En Mac no se captura la pantalla, así que el escritorio en sí no se rompe ni se deforma. |
| Lluvia de dinero<br>`fun.money_rain` | Caen sobres rojos y monedas de oro, unos 4 segundos. | — | ✓ | ✓ |
| Corazones<br>`fun.hearts` | Una oleada de corazones sube desde el cursor, unos 4 segundos. | — | ✓ | ✓ |
| Agujero negro<br>`fun.black_hole` | Un agujero negro en el cursor se traga la pantalla y la escupe de nuevo, unos 3 segundos. | — | ✓ | ✓<br>En Mac no se captura la pantalla, así que el escritorio en sí no se rompe ni se deforma. |
| Nieve<br>`fun.snow` | Cae una nevada por la pantalla, unos 10 segundos. | — | ✓ | ✓ |
| Pantalla rota<br>`fun.crack` | La pantalla se agrieta en el cursor y luego se recompone, unos 3 segundos. | — | ✓ | ✓ |
| Lluvia de meteoros<br>`fun.meteors` | La pantalla se oscurece y cruzan varios meteoros, unos 5 segundos. | — | ✓ | ✓ |

### Mousetroke

| Acción / ID | Función y ámbito de uso | Parámetros | Windows | Mac |
|---|---|---|---|---|
| Pausar / reanudar gestos<br>`mousetroke.toggle_pause` | Pausa o reanuda el reconocimiento de gestos en Mousetroke. | — | ✓ | ✓ |
| Abrir ajustes<br>`mousetroke.settings` | Abre los ajustes de Mousetroke. | — | ✓ | ✓ |
| Mostrar lista de gestos<br>`mousetroke.cheatsheet` | Lista los gestos de la app actual junto al cursor; elige uno para ejecutarlo. | — | ✓ | ✓ |
| Desactivar gestos en esta aplicación<br>`mousetroke.disable_here` | Detiene todos los gestos en la aplicación que hay bajo el puntero. Para deshacerlo, busca la aplicación en los ajustes y vuelve a activar los gestos. | — | ✓ | ✓ |
| Mostrar/ocultar botón flotante<br>`mousetroke.floater_toggle` | Muestra u oculta el botón flotante de las funciones experimentales. Ocultarlo es temporal; vuelve a aparecer tras reiniciar. | — | ✓ | Esta acción solo es compatible con Windows. |
| Mostrar botón flotante<br>`mousetroke.floater_show` | Muestra el botón flotante de las funciones experimentales. | — | ✓ | Esta acción solo es compatible con Windows. |
| Ocultar botón flotante<br>`mousetroke.floater_hide` | Oculta temporalmente el botón flotante de las funciones experimentales; vuelve a aparecer tras reiniciar. | — | ✓ | Esta acción solo es compatible con Windows. |

<!-- action-library:generated:end -->

Después de cambiar el registro o las traducciones, establece `UPDATE_ACTION_DOCS=1` y ejecuta `cargo test -p mousetroke-core --test action_docs` para actualizar los catálogos de los diez idiomas. Ejecuta el mismo comando sin esa variable para comprobar que las tablas guardadas en el repositorio están actualizadas.
