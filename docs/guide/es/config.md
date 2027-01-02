---
title: "Configuración, copia de seguridad y actualizaciones"
description: "Encuentra la configuración y los registros de Mousetroke, exporta y restaura los ajustes, recarga los cambios, actualiza la aplicación o desinstálala."
order: 11
---

# Configuración, copia de seguridad y actualizaciones

## Ubicaciones de archivos

| Archivo | Windows | Mac |
|---|---|---|
| Configuración | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| Registro del tiempo de ejecución | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

Los registros rotan a `mousetroke.log.old` tras superar 1 MB. **Acerca de → Ubicaciones de archivos** muestra las rutas reales. **Abrir carpeta** abre el directorio de configuración; **Abrir registro** abre el registro del tiempo de ejecución y **Exportar diagnóstico** guarda la versión, el sistema, un resumen de los ajustes y el registro reciente en un solo archivo junto al registro y lo copia al portapapeles, para adjuntarlo al informar de un problema. En **Importar y exportar**, **Mostrar en el Explorador de archivos** en Windows o **Mostrar en Finder** en Mac revela la configuración.

## Edición portátil (Windows)

Si quieres tener el programa y sus datos juntos (en una unidad USB o una carpeta sincronizada, o sin escribir en `%APPDATA%`), descarga [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip) y extráelo en una carpeta con permiso de escritura. Además de `mousetroke.exe`, el archivo contiene una plantilla, `mousetroke.ini.sample`. En el primer inicio, el programa la copia como `mousetroke.ini`:

```ini
[mousetroke]
edition=portable
data=data
```

Cuando `mousetroke.ini` está junto a `mousetroke.exe` y contiene `edition=portable`, la configuración, las estadísticas, el registro del tiempo de ejecución, el estado de las actualizaciones y la caché de la ventana de ajustes se guardan en la carpeta `data` junto al exe. `data=` puede cambiarse por una ruta relativa a la carpeta del exe o por una ruta absoluta (por ejemplo `D:\Sync\mousetroke`). **Acerca de** muestra **Portátil** tras el número de versión, y **Ubicaciones de archivos** muestra las rutas reales.

- La actualización automática solo reemplaza `mousetroke.exe`; `mousetroke.ini` y tus datos no se tocan. Si extraes un archivo más reciente sobre la carpeta, solo se reemplaza la plantilla, no tu `mousetroke.ini` editado. Haz los cambios en `mousetroke.ini`, no en la plantilla.
- La carpeta debe tener permiso de escritura. En una ubicación protegida como `C:\Program Files`, los datos no se pueden guardar y la actualización automática falla.
- Activar **Activar los gestos automáticamente al arrancar** sigue escribiendo una entrada de inicio en el registro, y la primera notificación del sistema registra el nombre de la aplicación que necesitan las notificaciones. Ambas cosas son por usuario y no requieren permisos de administrador.
- Para pasar de la edición normal a la portátil, primero elige **Salir** en la bandeja para cerrar Mousetroke y cierra la configuración; después copia los archivos de `%APPDATA%\mousetroke` a la carpeta `data`, o inicia la edición portátil y usa **Importar y exportar**. Elimina tanto `mousetroke.ini` como `mousetroke.ini.sample` para volver a la edición normal (si eliminas solo `mousetroke.ini`, se vuelve a crear a partir de la plantilla en el siguiente inicio). Tras modificar o eliminar `mousetroke.ini`, sal de Mousetroke, cierra la configuración y vuelve a iniciarlo para que el cambio surta efecto.
- Si la carpeta se sincroniza entre varios equipos (por ejemplo con Syncthing), añade también `local=%LOCALAPPDATA%\mousetroke` a `mousetroke.ini`. Las estadísticas, el registro, el estado de actualización y la caché de la ventana de configuración se quedan entonces en cada equipo; solo se comparten `mousetroke.exe`, `mousetroke.ini` y `config.json`. En un equipo nuevo basta con iniciar `mousetroke.exe` desde la carpeta sincronizada. Las `%VARIABLES%` se expanden; si una variable no existe, `local=` se ignora. Aun así, cambia la configuración en un solo equipo a la vez.
- No dejes que Mousetroke en dos equipos use los mismos datos a la vez (por ejemplo, la misma carpeta `data` en una unidad sincronizada); los ajustes guardados después sobrescriben los anteriores.

## Configuración de la pausa a pantalla completa

`settings.pause_on_fullscreen` es booleano y su valor predeterminado es `true`. `fullscreen_policy` en el ámbito de una aplicación admite `"inherit"` (predeterminado, seguir ajuste global), `"allow"` (mantener activos) o `"pause"` (pausar en pantalla completa). Ambos ajustes afectan a gestos del ratón y activadores de bordes. Si faltan los campos, se conserva el comportamiento anterior.

`disabled_buttons`, en el ámbito de una aplicación o un grupo, enumera los botones del ratón que pasan directamente a la aplicación: `"right"`, `"middle"`, `"x1"` y `"x2"`. De forma predeterminada está vacío. La versión 0.4.14 y las anteriores lo ignoran y lo eliminan al guardar la configuración.

`settings.scribble_bomb` es booleano y su valor predeterminado es `true`: cuando un gesto supera los 50 segmentos y se cancela, se lanza una bomba en el cursor (como máximo una vez cada 30 segundos y nunca con una aplicación a pantalla completa en primer plano).

`settings.stall_cancel_ms` es un tiempo en milisegundos y su valor predeterminado es `10000`: cuando aparece el rastro, quedarse quieto durante ese tiempo cancela el gesto. En las preferencias aparece como **Pausa a mitad del gesto antes de cancelarlo**. Con `0` se desactiva; solo se puede hacer en el archivo de configuración.

`settings.mac_reverse_wheel` es booleano, su valor predeterminado es `false` y solo tiene efecto en macOS: invierte el desplazamiento vertical de las ruedas de ratón normales y también los gestos con la rueda; el trackpad y el Magic Mouse no cambian. En las preferencias aparece como **Invertir la dirección de la rueda del ratón**.

`settings.trail.glow` es booleano, su valor predeterminado es `true` y no tiene efecto en Mac: con `false` se quita el resplandor alrededor del rastro y solo se dibuja una línea lisa del grosor configurado. En las preferencias aparece como **Aspecto → Rastro → Resplandor**.

`settings.trail.gray_unmatched` es booleano y su valor predeterminado es `false`: con `true`, el rastro es gris mientras no coincide con ningún gesto y recupera el color configurado cuando coincide. En las preferencias aparece como **Aspecto → Rastro → Gris hasta reconocerse**.

`settings.trail.gradient` hace que el rastro cambie de color a lo largo del recorrido: `"rainbow"` (arcoíris) o `"duo"` (dos colores); si falta o tiene otro valor, el rastro es de un solo color. Con dos colores va de `color_normal` a `settings.trail.color_end` (`#RRGGBB`, `#FF4D8D` de forma predeterminada) y vuelve, de forma repetida; la opacidad se toma de `color_normal`. En las preferencias aparece en **Aspecto → Rastro → Color**. Las versiones 0.4.14 y anteriores ignoran ambos campos y los eliminan al guardar la configuración.

`settings.label.background` es el color de fondo de las flechas, el nombre del gesto y otros avisos, con el formato `#RRGGBBAA` (`#14181CC8` de forma predeterminada). Los dos últimos dígitos son la opacidad: `00` significa sin fondo y, por debajo del 50 %, el texto lleva un contorno. En las preferencias aparece en **Aspecto → Nombre del gesto → Fondo**. Las versiones 0.4.18 y anteriores ignoran este campo y lo eliminan al guardar la configuración.

`settings.label.outline` es un valor booleano, `true` de forma predeterminada: con `false`, el texto nunca lleva contorno, por tenue que sea el fondo. En las preferencias aparece en **Aspecto → Nombre del gesto → Fondo → Contorno del texto**. Las versiones 0.4.18 y anteriores ignoran este campo y lo eliminan al guardar la configuración.

## Exportar, importar y restaurar

En **Importar y exportar → Archivo de configuración de Mousetroke**, haz clic en **Exportar…** y guarda una copia de seguridad JSON.

**Importar…** sirve para configuraciones que comparten otras personas. Abre una vista previa que lista los gestos del archivo por aplicación; los que marques se combinan con tu configuración actual y, por defecto, no se sustituye nada de lo que ya tienes. Los gestos que ejecutan comandos o scripts, o abren programas, se importan desactivados, con «(revisar)» detrás del nombre, para que los revises antes de activarlos. Los gestos con el mismo trazo que uno ya activado en el mismo sitio no se importan por defecto; si marcas uno, sustituye al gesto existente. Las preferencias no se importan salvo que marques esa opción, y aun así este equipo conserva su cuenta de sincronización y su idioma.

**Restaurar desde una copia de seguridad…** sustituye toda la configuración actual, incluidas las preferencias, por una copia de seguridad que exportaste. Se conserva la cuenta de sincronización de este equipo. Puedes deshacer una importación o una restauración con Ctrl+Z en Windows o ⌘+Z en Mac mientras la configuración esté abierta.

Antes de editar el JSON a mano, exporta una copia de seguridad. Para una restauración directa, cierra el motor y la ventana de configuración, sustituye `config.json` por la copia de seguridad y vuelve a abrir Mousetroke. Mantener la configuración cerrada evita que su autoguardado sobrescriba el archivo restaurado.

## Importar desde StrokesPlus.net

Solo disponible en Windows.

En **Importar y exportar → Importar desde StrokesPlus.net**, haz clic en **Elegir archivo y previsualizar…** y elige el archivo de configuración de StrokesPlus.net, `StrokesPlus.net.json`, para abrir la página de importación. Las acciones se agrupan por aplicación; cada fila muestra el dibujo, la acción convertida y cuántas veces se usó en StrokesPlus.net. Haz clic en una fila para ver los pasos o el script originales. Las acciones se reparten en tres pestañas:

- **Listo**: se convierte por completo. Las acciones activadas y que se han usado en StrokesPlus.net vienen seleccionadas por defecto.
- **Revisar**: se convierte, pero puede no comportarse exactamente igual; por ejemplo, un clic ahora se hace en la posición actual del puntero. Aquí también aparecen las acciones cuyo dibujo coincide con un gesto existente o con otro importado. Se importan desactivados con «(revisar)» después del nombre; compruébalos y luego actívalos.
- **Se omitirán**: no se importa, agrupado por motivo. Incluye los scripts de JavaScript modificados o escritos por ti (solo se convierten los scripts sin modificar que incluye StrokesPlus.net), las acciones que mezclan operaciones de ventana o aplicación con otros pasos, los atajos independientes, las expansiones de texto, las macros, las acciones de evento, los disparadores por región de pantalla y las reglas de aplicación que coinciden por clase o título de ventana.

**Listo** y **Revisar** tienen cada una **Seleccionar todo** y **No seleccionar ninguno**, que solo afectan a esa pestaña; **Restaurar sugerencias** recupera la selección inicial. **Ocultar los nunca usados** está activado por defecto; desactívalo para ver y seleccionar las acciones que nunca se usaron.

Con **Añadir a la biblioteca de gestos** marcado, las formas de los gestos se añaden a la biblioteca de gestos para que otras aplicaciones puedan reutilizarlas; ábrelo para elegir qué dibujos se añaden. Las reglas de aplicación se convierten en aplicaciones; una regla que enumera varios nombres de programa con `|` se convierte en un grupo; la regla de escritorio que incluye StrokesPlus.net se convierte en **Escritorio**; las aplicaciones ignoradas se convierten en aplicaciones con los gestos desactivados.

**Combinar con la configuración actual** añade a lo que ya tienes. **Sustituir los gestos actuales** borra primero tus gestos, la biblioteca de gestos, los grupos y las reglas de aplicación, y conserva tus preferencias. Puedes deshacer la importación con Ctrl+Z mientras la configuración esté abierta.

## Sincronizar con WebDAV

La configuración puede guardar una copia de la configuración en un servidor WebDAV como Jianguoyun (坚果云). En **Importar y exportar → Sincronización de configuración (WebDAV)**, actívala e indica la dirección del servidor (`https://dav.jianguoyun.com/dav/` por defecto), la cuenta, una contraseña de aplicación y la ruta del archivo remoto (`我的坚果云/mousetroke-config.json` por defecto; en Jianguoyun el archivo debe ir dentro de una carpeta de sincronización, escrito como «carpeta/archivo»). Prueba la conexión y luego, en la misma sección, sube la configuración actual o descárgala y reemplázala. Las contraseñas de aplicación de Jianguoyun se crean en Información de la cuenta → Seguridad; usa esa contraseña, no la de inicio de sesión. La sincronización es manual y nunca se ejecuta en segundo plano; subir sobrescribe el archivo remoto y descargar reemplaza la configuración de este equipo (Ctrl+Z o ⌘+Z lo deshace mientras la configuración está abierta). Las credenciales se guardan en claro en `config.json` y no aparecen en el informe de diagnóstico.  La copia subida no incluye la cuenta, la contraseña de aplicación ni los ajustes de sincronización: cada equipo pone los suyos, y todo lo demás, preferencias incluidas, viaja con el archivo.

La dirección del servidor también puede empezar por `http://`. Las direcciones de la red local funcionan directamente; con una dirección de internet, Mousetroke explica los riesgos la primera vez y solo se conecta cuando lo confirmas. http no está cifrado: la cuenta, la contraseña de aplicación y la configuración se envían en claro; usa https siempre que puedas.

## Recargar y restablecer

El motor vigila la marca de tiempo del archivo de configuración. Windows comprueba aproximadamente una vez por segundo; Mac comprueba en la rama de mantenimiento programada cada dos segundos. Un cambio recibido durante un gesto se aplica cuando termina la captura. Un JSON no válido deja en uso la configuración activa anterior y registra un error en el registro.

Mientras el archivo de configuración se pueda leer, la interfaz no tiene ningún botón de restablecimiento a los valores predeterminados. Para empezar con los valores integrados, sal de Mousetroke y cierra la configuración, haz una copia de seguridad y elimina o renombra `config.json`, y vuelve a abrir. Un archivo ausente se inicializa con los valores predeterminados de la plataforma. Un archivo dañado no se sobrescribe. Haz clic en **Usar valores predeterminados y conservar el archivo original** en la parte superior de la ventana de configuración para volver a los valores predeterminados; el archivo dañado se conserva con otro nombre en la misma carpeta.

## Actualizaciones

**Preferencias → Buscar actualizaciones automáticamente** está activado de forma predeterminada y consulta GitHub una vez al día. Desactívalo ahí para detener las comprobaciones automáticas. Usa **Acerca de → Buscar actualizaciones** para una comprobación manual y **Novedades** para las notas de la versión. Un elemento de menú de nueva versión también abre Acerca de. Si no se puede acceder a GitHub, la comprobación cambia automáticamente al mirror `dl.mousetroke.com`. En Windows y Mac, la descarga desde la aplicación también cambia, con la misma verificación SHA-256.

En Windows, **Actualizar ahora** descarga el ejecutable, verifica su SHA-256, sustituye la copia en ejecución y reinicia. **Abrir página de descarga** está disponible para la instalación manual.

En Mac, **Actualizar ahora** descarga el DMG, comprueba el SHA-256, la identidad del bundle, la versión y el requisito de firma, sustituye la aplicación y reinicia. El bundle antiguo va a la Papelera tras el apagado; si falla la sustitución o el relevo al reiniciar, se restaura. **Descargar manualmente** está disponible si la carpeta de instalación no permite escritura o si la actualización falla. Las actualizaciones desde la aplicación evitan otro aviso de cuarentena del navegador y conservan la identidad de instalación usada para los permisos. Una descarga nueva desde el navegador puede necesitar **Abrir igualmente** de nuevo.

En Linux no se descarga ni se instala nada automáticamente. Cuando hay una versión nueva, aparecen una notificación y una entrada en el menú de la bandeja. **Descargar paquete** descarga el deb en el navegador; haz doble clic para instalarlo y vuelve a abrir Mousetroke desde el menú de aplicaciones. Aquí el SHA-256 no se comprueba automáticamente; si lo necesitas, compáralo con `SHA256SUMS.txt` en la página de la versión.

## Desinstalar

Windows: desactiva **Activar los gestos automáticamente al arrancar** en Preferencias, elige **Salir** en la bandeja, cierra la configuración y luego elimina el ejecutable y `%APPDATA%\mousetroke` si ya no necesitas los ajustes ni los registros. En la edición portátil, tras desactivar el inicio con Windows, basta con eliminar la carpeta completa; si `data=` apunta a otra ubicación, elimina también esa carpeta por separado.

Mac: elige **Salir** en la barra de menús, cierra la configuración y elimina `Mousetroke.app`. Para eliminar también los datos, borra `~/Library/Application Support/mousetroke` y `~/Library/Logs/mousetroke`. Quita Mousetroke de los ítems de inicio de sesión en Ajustes del Sistema. Conserva una copia exportada por si vuelves a instalarlo.

Consulta la [solución de problemas](troubleshooting.md) para los errores de configuración y los registros ausentes.
