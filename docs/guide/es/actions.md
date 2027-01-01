---
title: "Acciones"
description: "Elige una acción predefinida de la biblioteca o edita teclas, ventanas, aplicaciones, URL, comandos, menús y Lua en las acciones avanzadas."
order: 5
---

# Acciones

Selecciona o crea un gesto y haz clic en **Elegir acción** dentro de **Acción**. Busca lo que quieres hacer o explora una categoría, rellena los parámetros necesarios y haz clic en **Usar esta acción**. La [biblioteca de acciones](action-library.md) enumera todas las acciones predefinidas y su disponibilidad en Windows y Mac, incluidas las de texto literal, fecha y hora, distribución de ventanas y energía. La categoría **Diversión** reúne animaciones a pantalla completa, como fuegos artificiales, una bomba o lluvia de dinero; solo se reproducen sobre la pantalla y no afectan a ninguna ventana. Selecciona una y haz clic en **Probar** para verla.

Las acciones existentes muestran **Cambiar**. Las acciones predefinidas que se pueden representar como una acción avanzada editable también ofrecen **Convertir en acción avanzada**; las nativas explican por qué no se pueden convertir. **Enviar un atajo…**, arriba del selector, graba una combinación de teclas en el momento; la categoría **Avanzadas** abre los comandos, Lua y los menús. Los editores siguientes siguen disponibles, también desde **Cambiar tipo de acción**.

**Linux · Capturar y anotar** — En la pantalla del gesto, arrastra para seleccionar un área, haz clic en una ventana o usa el área del gesto. Copia directamente o añade anotaciones, pixela zonas y toma muestras de color antes de copiar o guardar en PNG. La captura requiere `kde-spectacle` y «Guardar como» requiere `kdialog`. No se pueden fijar capturas.

**Linux · Capturar y reconocer texto / Capturar y enviar a la IA** — Rodea una zona o arrastra un rectángulo para copiar el texto o verlo en un panel. Solo las acciones con modelo envían la selección al servicio configurado. La cartera de KDE guarda la clave. Paquetes para capturas y reconocimiento local

`sudo apt install kde-spectacle tesseract-ocr tesseract-ocr-eng tesseract-ocr-spa`

## Enviar teclas

Para crear esta acción, haz clic en **Enviar un atajo…** arriba del selector, graba o escribe una combinación y haz clic en **Usar esta acción**; después edítala aquí. Introduce una [secuencia de teclas](key-sequences.md), o haz clic en **Grabar**, pulsa el atajo y haz clic en **Hecho**. Por ejemplo, `^c` copia en Windows; `#c` copia en Mac. **Ayuda de sintaxis** abre la guía de sintaxis.

Antes de enviar, Mousetroke activa la ventana que estaba bajo el cursor cuando empezó el gesto (en Mac además la trae al frente), y las teclas van a ella en lugar de al programa que tiene el foco. La excepción son los gestos de los bordes de pantalla: sus teclas van a la aplicación en primer plano. Para escribir texto literalmente, elige **Insertar texto** en la [biblioteca de acciones](action-library.md), o usa la [entrada en modo texto](key-sequences.md#texto-y-escape) mediante Lua.

## Acciones de ventana

Elige una operación, aplicada al objetivo del gesto:

| Operación | Comportamiento |
|---|---|
| Minimizar | Minimiza la ventana. |
| Maximizar / restaurar | Alterna entre el tamaño maximizado y el restaurado. |
| Cerrar | Pide a la ventana que se cierre. |
| Siempre encima / quitar | Alterna el siempre encima en Windows; no admitido y desactivado en el editor de Mac. |

El control de ventanas en Mac usa Accesibilidad. **Maximizar / restaurar** pulsa el botón de Zoom de la aplicación, de modo que el tamaño resultante sigue el comportamiento de esa aplicación; no solicita la pantalla completa nativa y omite las ventanas ya minimizadas. Las aplicaciones pueden diferir en qué operaciones de ventana exponen.

## Abrir una aplicación

**Aplicación** acepta un ejecutable en Windows; **Examinar…** lo selecciona. En Mac usa un ID de bundle como `com.apple.Safari`, una ruta `.app` o una ruta de ejecutable. **Argumentos** es opcional. En Mac, los argumentos se dividen gestionando las comillas; usa rutas completas para los ejecutables de línea de comandos.

**Si ya está en ejecución** ofrece **Cambiar a ella** o **Abrir otra instancia**. Windows también ofrece **Ejecutar como administrador**. Mac no admite la elevación ni las opciones de lanzamiento con filtro de ventana. No hay campos de clase/título/expresión regular en el editor de acciones actual.

## Abrir una URL

Rellena **URL** y, opcionalmente, **Navegador**. Deja Navegador vacío para usar el navegador predeterminado. Windows acepta un ejecutable de navegador; Mac acepta un ID de bundle de navegador o una ruta de aplicación. Los botones **Insertar** añaden marcadores para el texto seleccionado, el texto del portapapeles, el nombre de la aplicación, el Id. de proceso o el título de la ventana.

Para la búsqueda web con texto seleccionado, pon esta URL:

```text
https://www.google.com/search?q=%MS_SELECTED_TEXT%
```

Selecciona texto en una aplicación y luego realiza el gesto. El texto se codifica como URL dentro de la plantilla; las plantillas de búsqueda y traducción siguen usando el servicio elegido aunque la selección sea una dirección. Solo cuando el campo URL contiene únicamente `%MS_SELECTED_TEXT%`, Mousetroke abre directamente las direcciones seleccionadas que empiezan por `http://`, `https://` o `www.`; a `www.` se le añade el prefijo `https://`. Las direcciones con terminaciones comunes, como `github.com/eiaao`, se reconocen sin prefijo. La acción integrada «Buscar en la web» también abre directamente una dirección seleccionada en lugar de buscarla.

## Ejecutar un comando

Introduce el comando en el área de texto. **Insertar** añade variables. Windows lo ejecuta mediante un `cmd.exe /C` oculto; Mac usa `/bin/zsh -c`. Esto es sintaxis de shell, así que entrecomilla correctamente los argumentos. El texto sustituido no se escapa para el shell; evita pasar texto seleccionado no fiable a los comandos.

Por ejemplo, el siguiente comando de Windows abre el Administrador de tareas:

```text
taskmgr.exe
```

En Mac, usa **Abrir una aplicación** con `com.apple.ActivityMonitor` en su lugar.

## Medios y sistema

El editor ofrece **Reproducir / pausar**, **Pista siguiente**, **Pista anterior**, **Subir volumen**, **Bajar volumen**, **Silenciar**, **Subir brillo** y **Bajar brillo**.

El brillo en Windows se ajusta por defecto en 10 puntos porcentuales usando DDC/CI con una alternativa WMI. Para cambiar el paso (de 1 a 50), usa **Más brillo** o **Menos brillo** de la [biblioteca de acciones](action-library.md). El brillo en Mac envía las teclas de brillo de la pantalla integrada; el DDC/CI externo no está admitido. En Mac, las funciones de brillo de Lua pueden leer y ajustar la pantalla integrada. Consulta los [bordes de pantalla](screen-edges.md).

## Mostrar un menú

Haz clic en **+ Añadir un elemento de menú**, introduce el **Nombre del elemento de menú** y luego elige una acción dentro de cada elemento. Haz clic en la flecha delante de un elemento, o en la acción bajo su nombre, para desplegarlo o contraerlo; los elementos nuevos se despliegan automáticamente. Usa **Subir**, **Bajar** y **Eliminar el elemento de menú** para organizarlo. El menú aparece en la posición del gesto. El editor no expone ningún campo de número de columnas ni ofrece otro tipo de menú dentro de un elemento. Mac y Linux admiten una sola columna; los ajustes de varias columnas se marcan como no admitidos.

Haz clic en el icono de un elemento para cambiarlo u ocultarlo. Usa separadores para agrupar elementos. Los que no tienen acción aparecen en gris. En Windows y Linux puedes ajustar el estilo y el tamaño en Preferencias. En Mac se usa el menú del sistema. Al abrir los ajustes, la aplicación solicita los iconos de sitios web que faltan o han caducado usando solo el dominio de cada URL. El sitio puede ver tu IP y la hora de la solicitud.

## Script de Lua

Pega un script completo que defina `ms_action`. El editor enlaza a [Fundamentos de Lua](lua-basics.md), la [referencia de la API](lua-api.md) y los [ejemplos](lua-examples.md). El área de texto acepta Tab como dos espacios.

<a id="variables"></a>

## Variables

Usa estos marcadores en **Abrir una URL → URL**, **Ejecutar un comando** y **Abrir una aplicación → Aplicación / Argumentos**. No se expanden en las cadenas de teclas, el código Lua, los nombres de menú ni en Navegador.

| Variable | Valor |
|---|---|
| `%MS_SELECTED_TEXT%` | Selección capturada cuando la acción la necesita; vacía si no está disponible. |
| `%MS_CLIPBOARD_TEXT%` | Texto actual del portapapeles, capturado bajo demanda. |
| `%MS_PID%` | Id. de proceso del objetivo. |
| `%MS_EXE%` | Identidad del ejecutable objetivo: ruta en Windows; ID de bundle o ruta de ejecutable en Mac. |
| `%MS_APP_NAME%` | Parte del nombre de archivo de la identidad, que en Mac puede ser un ID de bundle. |
| `%MS_WID%` | Identificador de ventana de la plataforma como texto decimal. |
| `%MS_WIN_NAME%` | Título de la ventana objetivo; en Mac se obtiene mediante Accesibilidad cuando es necesario. |
| `%MS_MOUSE_X%`, `%MS_MOUSE_Y%` | Coordenadas de pantalla del inicio del gesto. |
| `%MS_MOUSE_Y_FLIP%` | Coordenada inferior de la pantalla virtual menos la coordenada Y del inicio del gesto. |
| `%MS_GESTURE_LEFT%`, `%MS_GESTURE_TOP%`, `%MS_GESTURE_RIGHT%`, `%MS_GESTURE_BOTTOM%` | Coordenadas de pantalla izquierda, superior, derecha e inferior del recuadro que envuelve el trazo del gesto (derecha e inferior incluidas); solo existen al ejecutar un gesto. |
| `%MS_TARGET_MODE%` | Siempre `UnderCursor`; se conserva para scripts antiguos. |

Las variables de objetivo no disponibles pueden faltar; los marcadores desconocidos quedan sin cambios. Solo el texto seleccionado recibe codificación de URL automática en una plantilla de URL. Las demás sustituciones se insertan tal cual. Lua usa los [argumentos de entrada](lua-basics.md#argumentos-de-entrada) y las funciones de `ms` en lugar de la expansión de marcadores.
