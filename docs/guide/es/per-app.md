---
title: "Reglas por aplicación"
description: "Añade aplicaciones, grupos de aplicaciones, personaliza gestos, excluye aplicaciones y configura la pausa a pantalla completa con excepciones por aplicación."
order: 6
---

# Reglas por aplicación

## Añadir una aplicación

Haz clic en **Agregar aplicación…** en la barra lateral. Elige **Definir gestos específicos** o **Desactivar gestos en ella** y, a continuación:

- Selecciona una entrada en **En ejecución**.
- Haz clic en **Elegir una ventana** y luego haz clic en la ventana de la aplicación; Esc o el clic derecho cancelan.
- Usa **Examinar…** para elegir la aplicación.
- Suelta una aplicación o su acceso directo en la ventana de configuración. Mac admite bundles `.app` y archivos ejecutables; sus ámbitos usan ID de bundle cuando están disponibles.

Las reglas de Windows pueden coincidir con un nombre de ejecutable o una ruta completa, sin distinguir mayúsculas de minúsculas. Las identidades de aplicaciones de Mac suelen tener el aspecto de `com.apple.Safari`. Usa el selector en lugar de adivinar la identidad. El ámbito de la aplicación aparece en la barra lateral y puede tener sus propios gestos de ratón y bordes de pantalla.

## Gestos específicos y globales

**Todas las aplicaciones** contiene los gestos globales. Un gesto específico de una aplicación tiene prioridad sobre el gesto global correspondiente. Con **Usar también los gestos globales** activado, las asignaciones globales siguen disponibles cuando las de la aplicación no coinciden. Desactívalo para usar solo los gestos de esa aplicación.

Por ejemplo, añade un navegador, crea un gesto de botón derecho `↓→` y asigna allí una acción distinta. Las demás aplicaciones conservan la acción global de `↓→`. Para copiar una configuración existente, usa [Duplicar](gestures.md#buscar-copiar-y-desactivar) dentro de su ámbito y edita la asignación. Para grabar un trazo una sola vez y darle una acción distinta en cada aplicación, usa la [biblioteca de gestos](gesture-library.md).

El editor de gestos muestra dónde se guarda la asignación. Haz clic derecho en el gesto de la lista y elige **Copiar a / Mover a…**, selecciona las aplicaciones de destino y haz clic en **Copiar** o **Mover**. Puedes elegir varias aplicaciones ya añadidas a la vez o añadir una aplicación desde el cuadro de diálogo. Las copias tienen ajustes independientes; al mover, la asignación se elimina de su ámbito original. Si un destino ya tiene el mismo dibujo, elige si omitirlo o reemplazarlo. Toda la operación se puede deshacer desde el aviso. Una asignación copiada a una aplicación con los gestos desactivados se conserva, pero no se ejecutará hasta que se activen los gestos en ella.

## Escritorio

**Escritorio** en la barra lateral reúne los gestos dibujados en una zona vacía del escritorio. Funciona como el ámbito de una aplicación: puedes darle sus propios gestos, elegir **Usar también los gestos globales** o desactivar **Usar gestos**. En Windows usa de forma predeterminada los gestos globales y los bordes de pantalla, además de dos gestos de escritorio: el dibujo de **Nueva pestaña** crea una carpeta nueva, y mantener pulsado el botón derecho mientras se hace clic con el botón izquierdo cambia el nombre del icono seleccionado.

En el escritorio se omiten cerrar, minimizar, maximizar o fijar una ventana, salir de una aplicación y forzar su cierre, para que no puedan abrir el cuadro de apagado ni cerrar el Explorador de archivos.

Los ajustes procedentes de una versión anterior no incluyen **Escritorio**, ni tampoco aquellos en los que lo quitaste: elige **Escritorio** en la parte superior de la lista **Agregar aplicación…**, o usa **Elegir una ventana** y haz clic en el escritorio. En Windows, al añadirlo se incorporan los dos gestos integrados. Con **Usar también los gestos globales** desactivado, los bordes de pantalla globales heredados dejan de responder en el escritorio; los bordes de pantalla definidos en **Escritorio** siguen funcionando.

En Mac, **Escritorio** se puede añadir de las dos formas y empieza vacío; mientras no lo añadas, los gestos dibujados allí se aplican a la aplicación en primer plano. Una vez añadido, funcionan en las zonas vacías del escritorio y sobre los iconos, y los widgets del escritorio conservan su propio menú contextual; las ventanas del Finder siguen contando como Finder. Un **Escritorio** sincronizado desde Windows también funciona en Mac, pero sus dos gestos integrados envían teclas de Windows; en Mac, cámbialas por `#+n` (nueva carpeta) y `{ENTER}` (cambiar nombre). Las teclas de los gestos del escritorio actúan donde empieza el gesto. Si empiezas sobre un icono sin seleccionar, primero se selecciona. Si empiezas sobre un icono seleccionado o en una zona vacía, las teclas se envían enseguida cuando el escritorio tiene el foco, y se conserva la selección, aunque sea múltiple. Si el escritorio no tiene el foco, por ejemplo porque estás usando una ventana del Finder, Mousetroke hace primero un clic en el punto de inicio y devuelve el puntero a su sitio: una zona vacía no cambia la selección, y un icono queda como el único seleccionado. Si hay una tecla modificadora o un botón del ratón pulsado, si el punto de inicio está tapado, si pulsas una tecla o un botón mientras tanto o si el escritorio no está listo en 1 segundo, no se envía nada y aparece «Haz clic primero en el escritorio y vuelve a dibujar el gesto». Las secuencias que solo contienen clics o desplazamiento no necesitan el foco y se ejecutan directamente. El clic automático se ha probado en macOS 27; si no funciona en una versión anterior, aparece el mismo mensaje.

En Linux, **Escritorio** solo se puede añadir desde la lista **Agregar aplicación…**; empieza vacío y no admite bordes de pantalla.

## Grupos de aplicaciones

Pon un tipo de aplicaciones en un mismo grupo y los gestos del grupo se aplican a todas las aplicaciones que contiene, sin configurarlos aplicación por aplicación. Haz clic en **Grupo** en la parte superior de la barra lateral para crear uno: empieza con los sugeridos **Navegadores**, **Editores de código**, **Ofimática** y **Chat** (solo se listan las aplicaciones detectadas en este equipo; puedes añadir o quitar aplicaciones) o crea un grupo vacío. El nombre y el icono se pueden cambiar; el icono puede ser uno integrado o el de una aplicación del grupo. Una instalación nueva (primer arranque, sin archivo de configuración) incluye solo los grupos con al menos una aplicación detectada en este equipo; por ejemplo, sin ninguna aplicación de ofimática no hay grupo **Ofimática**. No tienen gestos, así que el comportamiento es el mismo que sin grupos, y cada uno conserva la lista completa de aplicaciones sugeridas, de modo que una aplicación similar que instales después se incorpora sola. En el diálogo de nuevo grupo, los integrados aparecen bajo **Grupos sugeridos**: se ocultan los que no tienen ninguna aplicación detectada en este equipo, y los que ya creaste aparecen al final (puedes crear otro igualmente).

La página del grupo permite añadir y quitar sus aplicaciones, ajustar **Usar gestos**, **Usar también los gestos globales** y **En pantalla completa**, y añadir gestos y esquinas de activación igual que en una aplicación. Una aplicación solo puede pertenecer a un grupo: cámbiala en **Grupo** de la página de la aplicación, o añádela desde la página de un grupo para moverla desde el anterior. Los grupos de la barra lateral se despliegan para mostrar sus aplicaciones debajo, y la fila del grupo indica cuántos gestos tiene. También aparecen las aplicaciones sin ajustes propios; ábrelas para añadirles gestos exclusivos. Al añadir una aplicación puedes elegir directamente el grupo; si la añades desde la página de un grupo, ese grupo queda seleccionado.

También puedes usar tu propia imagen como icono del grupo: haz clic en **Subir imagen…** en el selector de iconos (PNG, JPG, WebP, SVG o ICO) y arrastra y haz zoom para recortar un cuadrado. La imagen se reduce a un icono pequeño y se guarda en el archivo de configuración, así que viaja con las configuraciones exportadas. En la barra lateral, haz clic en el grupo seleccionado para expandirlo o contraerlo. Haz clic derecho en un grupo o aplicación para abrir un menú con añadir gesto, cambiar nombre, cambiar icono, añadir aplicaciones, mover al grupo, activar o desactivar, cambiar **Usar también los gestos globales**, o eliminar. Pulsa F2 con un grupo o aplicación seleccionados para cambiarle el nombre en la propia barra lateral. También puedes arrastrar: suelta una aplicación sobre un grupo para meterla, fuera de cualquier grupo para sacarla o entre dos aplicaciones para colocarla ahí; arrastra los grupos para reordenarlos. Las aplicaciones se ordenan por nombre hasta que las arrastras; después se mantiene tu orden y las nuevas van al final. El orden solo afecta a la barra lateral. Esc cancela el arrastre. Haz clic derecho en una zona vacía de la lista para añadir una aplicación o crear un grupo.

El orden de coincidencia es aplicación → grupo → **Todas las aplicaciones**: primero los gestos de la propia aplicación, después los del grupo y por último los globales. Si una aplicación desactiva **Usar también los gestos globales**, no se usan ni los del grupo ni los globales; si un grupo desactiva **Usar también los gestos globales**, sus aplicaciones solo usan los suyos y los del grupo. Si un grupo desactiva **Usar gestos**, las aplicaciones del grupo sin ajustes propios no responden a los gestos y las que tienen ajustes propios siguen los suyos. **En pantalla completa** sigue el ajuste de la aplicación; cuando esta elige «Seguir ajuste global», se consulta después el grupo.

Eliminar un grupo elimina también sus gestos, pero se conservan los ajustes propios de las aplicaciones. Si el grupo tiene gestos, se pide confirmación antes y se listan las aplicaciones afectadas. La eliminación se puede deshacer.

La primera vez que se guarda una configuración con grupos, la anterior se copia como `config.v2.bak.json`. Las versiones 0.3.10 y anteriores no pueden leer una configuración con grupos, así que no vuelvas a una versión anterior después de usar grupos; si tienes que hacerlo, elimina antes los grupos o recupera esta copia.

## Desactivar los gestos en una aplicación

Selecciona la aplicación en la barra lateral y desactiva **Usar gestos**. Esto desactiva sus propios gestos, los gestos globales y los disparadores de borde. Los botones derecho, central y laterales pasan con normalidad. Las asignaciones guardadas se conservan; al volver a activar **Usar gestos** se restauran. El botón de papelera **Quitar esta aplicación**, arriba a la derecha de la página de la aplicación, elimina el ámbito específico de la aplicación.

Para dejarle a una aplicación un solo botón no hace falta desactivar todos los gestos. En **Botones del ratón desactivados**, en la página de la aplicación o del grupo, selecciona el botón derecho, el central o los laterales. Por ejemplo, si tu programa de CAD gira la vista con el botón central, desactívalo y los gestos con el botón derecho seguirán funcionando. Un botón desactivado pasa directamente a la aplicación: no se ejecutan los gestos que empiezan con él (globales, del grupo y de la propia aplicación) ni «borde de la pantalla + ese botón». Los gestos que empiezan con otro botón, como derecho + central, no se ven afectados. Los botones desactivados en un grupo se aplican a todas sus aplicaciones y no se pueden reactivar en la página de una aplicación; las aplicaciones con **Usar también los gestos globales** desactivado no se ven afectadas.

Esto es útil para el escritorio remoto, las máquinas virtuales, el modelado 3D, las herramientas de diseño y los editores de juegos que usan el arrastre con el botón derecho o central. La lista **Se sugiere desactivarlos** del selector muestra las aplicaciones conocidas de estas categorías que se detectan en este equipo, y permite desactivarlas todas a la vez.

En Windows también puedes escribir en el cuadro de búsqueda del selector el nombre de archivo de un programa, como `photoshop.exe`; separa varios nombres con comas o espacios para desactivarlos todos a la vez. La coincidencia usa el nombre del archivo, no distingue mayúsculas de minúsculas y vale sea cual sea el lugar de instalación.

También puedes asignar a un gesto la acción **Desactivar gestos en esta aplicación**: dibújalo en una aplicación para desactivar allí los gestos. Con gestos no se pueden volver a activar en esa aplicación; vuelve a abrir los ajustes y activa de nuevo **Usar gestos**.

## Pantalla completa y primera ejecución

La pausa automática a pantalla completa está activada de forma predeterminada: el motor evita iniciar gestos y disparadores de borde mientras la aplicación en primer plano se detecta a pantalla completa. Cubre los juegos, el vídeo y las presentaciones a pantalla completa; es independiente del estado de pausa manual. En Windows, la detección comprueba una ventana sin bordes que cubra su monitor y excluye las ventanas del escritorio o del shell. Mac compara la ventana de la aplicación en primer plano con los límites de la pantalla. Por eso, una aplicación con aspecto de pantalla completa puede comportarse de forma distinta en las dos plataformas.

Desactiva “Pausar gestos en pantalla completa” en Preferencias para cambiar el ajuste global. En “En pantalla completa”, cada aplicación ofrece “Seguir ajuste global”, “Mantener activos” y “Pausar gestos”; la elección explícita de la aplicación tiene prioridad. Para usar gestos globales en Chrome a pantalla completa, añade Chrome, conserva la herencia de gestos globales y elige “Mantener activos”. No hace falta añadir gestos propios. La pausa manual y las exclusiones siguen vigentes.

Para un juego en ventana o un escritorio remoto, añade una exclusión explícita. Para pausar en todas partes, usa el [comando de la bandeja o de la barra de menús, o el atajo de pausa](getting-started.md#pausa).

La guía de primera ejecución muestra las aplicaciones detectadas que suelen necesitar su propio arrastre con el ratón. Las entradas marcadas quedan desactivadas al terminar. Revísalas antes de continuar. La configuración integrada de Mac también incluye ámbitos desactivados para las aplicaciones de exclusión sugeridas que están instaladas en este equipo (las que no están instaladas se omiten); estos no tienen asignaciones específicas. Puedes cambiar las exclusiones más tarde desde la barra lateral.

Siguiente: [biblioteca de gestos](gesture-library.md), [acciones](actions.md), [copia de seguridad de la configuración](config.md), [solución de problemas](troubleshooting.md).
