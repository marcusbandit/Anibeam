# es translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = Inicio
nav-library = Biblioteca
nav-airing = En emisión
nav-feed = Feed
nav-watching = Viendo
nav-stats = Estadísticas
nav-metadata = Info de la serie
nav-downloads = Descargas
nav-settings = Ajustes
nav-series = Serie
nav-player = Reproductor
# The control panel of a linked TV (#1977)
nav-cast = Transmisión
nav-show = Serie
nav-recommended = Recomendadas

## StatusStrip

status-strip-errors = { $count ->
    [one] { $count } error
   *[other] { $count } errores
}

## ScanSummary

scan-summary-nothing = Aún no hay nada que mostrar
scan-summary-found = { $count ->
    [one] { $count } serie encontrada
   *[other] { $count } series encontradas
}, { $recognised } reconocidas
scan-summary-found-need = { $count ->
    [one] { $count } serie encontrada
   *[other] { $count } series encontradas
}, { $recognised } reconocidas, { $need } por reconocer
scan-summary-episodes = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodios
} en el disco.
scan-summary-episodes-watched = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodios
} en el disco, { $watched } ya vistos en { $tracker }.
scan-summary-title = Carpeta añadida
scan-summary-count-found = encontradas
scan-summary-count-recognised = reconocidas
scan-summary-count-need = por reconocer
scan-summary-later = Más tarde
scan-summary-match = Reconocer { $count }
scan-summary-open-library = Abrir biblioteca

## UpdateNotice

update-notice-check-failed = Anibeam no pudo buscar actualizaciones. Comprueba tu conexión a internet y vuelve a intentarlo.
update-notice-up-to-date = Anibeam está al día
update-notice-downloading = Descargando Anibeam { $version }
update-notice-ready = Anibeam { $version } está listo
update-notice-failed = La actualización falló
update-notice-on-aur = Anibeam { $version } está en el AUR
update-notice-in-repo = Anibeam { $version } está en el repositorio de { $manager }
update-notice-out = Anibeam { $version } está disponible
update-notice-out-titled = Anibeam { $version } “{ $title }” está disponible
update-notice-progress = { $percent } %, { $got } de { $total } MB
update-notice-from-source = Esta copia está compilada desde el código: haz pull y recompila
update-notice-no-download = No hay descarga disponible para este ordenador
update-notice-retry = Reintentar
update-notice-update = Actualizar
update-notice-restart = Reiniciar
update-notice-copied = Copiado
update-notice-copy = Copiar
update-notice-release-page = Página de la versión
update-notice-later = Más tarde

## WhatsNew

whats-new-title = Novedades
whats-new-got-it = Entendido
whats-new-github = Registro de cambios completo en GitHub

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = d MMM HH:mm
activity-drawer-stage-library = Biblioteca
activity-drawer-stage-metadata = Metadatos
activity-drawer-stage-trackers = Trackers
activity-drawer-stage-franchise = Franquicia
activity-drawer-stage-playback = Reproducción
activity-drawer-stage-store = Almacén
activity-drawer-stage-system = Sistema
activity-drawer-stage-downloads = Descargas
activity-drawer-level-info = Info
activity-drawer-level-warn = Aviso
activity-drawer-level-error = Error
activity-drawer-copied-line = Línea copiada
activity-drawer-title = Actividad
activity-drawer-copied = Copiado
activity-drawer-copy = Copiar
activity-drawer-clear-every = Borrar todas las líneas
activity-drawer-copy-tip = Haz clic para copiar la línea
activity-drawer-fold = Plegar
activity-drawer-empty-technical = Aún no hay nada registrado.
activity-drawer-empty = Aún no hay nada que contar. La actividad de Anibeam aparecerá aquí.
activity-drawer-watched-one = Episodio { $episode } visto
activity-drawer-watched-run = Episodios { $first } a { $last } vistos
activity-drawer-watched-list = Episodios { $list } vistos
activity-drawer-reached = Visto hasta el episodio { $episode }
activity-drawer-moved = Pasada a { $list }
activity-drawer-out = Salió el episodio { $episode }
activity-drawer-yesterday = Ayer
activity-drawer-log = Registro

## ActivityColumn

activity-column-episode-run = Episodios { $first } a { $last }
activity-column-episode-list = Episodios { $list }
activity-column-downloads = { $count ->
    [one] { $count } descarga
   *[other] { $count } descargas
}
activity-column-batch = Descarga en lote
activity-column-download = Descarga
activity-column-name-batch = { $title }, un lote
activity-column-name-episode = { $title }, episodio { $number }
activity-column-title = Actividad
activity-column-down = bajada
activity-column-up = subida
activity-column-not-connected = { $client } no está conectado, así que Anibeam no puede mostrar sus descargas.
activity-column-connect-again = Reconectar
activity-column-downloading = Descargando ahora
activity-column-fewer = Menos
activity-column-more = Y { $count } más
activity-column-nothing-downloading = No se está descargando nada.
activity-column-finished-today = Terminado hoy
activity-column-today = Hoy
activity-column-today-empty = Las búsquedas, descargas y suscripciones nuevas aparecen aquí según ocurren.
activity-column-stopping = Deteniendo
activity-column-starting = Iniciando
activity-column-start-tip = Empezar a descargar
activity-column-stop-tip = Dejar de descargar; se conserva lo descargado
activity-column-cancelling = Cancelando
activity-column-cancel-all-tip = Cancelar estas descargas
activity-column-cancel-tip = Cancelar esta descarga
activity-column-size-of = { $got } de { $total }
activity-column-time-format = HH:mm
activity-column-left = faltan { $time }
activity-column-waiting-peers = Esperando pares
activity-column-episodes-done = { $count ->
    [one] { $done } de { $count } episodio hecho
   *[other] { $done } de { $count } episodios hechos
}
activity-column-cube-skipped = Episodio { $number }: omitido
activity-column-cube-done = Episodio { $number }: hecho
activity-column-cube-progress = Episodio { $number }: { $percent } %

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = Listo
frame-strip-progress = { $doing }, { $done } de { $total }
frame-strip-idle = No hay nada en marcha
frame-strip-time-format = HH:mm
frame-finish-sign-in = Termina primero de iniciar sesión en { $tracker }
frame-did-not-work = Eso no funcionó.
frame-could-not-open = Anibeam no pudo abrir eso. Cópialo y ábrelo tú.
frame-copy = Copiar
frame-copied = Copiado
frame-status-refused = { $tracker } rechazó la actualización
frame-status-refused-why = { $tracker } rechazó la actualización: { $why }
frame-lists-refused = No se { $count ->
    [one] pudo pasar 1 serie
   *[other] pudieron pasar { $count } series
} a { $tracker }; mira el registro de actividad
frame-lists-moved = { $count ->
    [one] 1 serie pasada
   *[other] { $count } series pasadas
} a { $tracker }
frame-notes-refused = { $tracker } no pudo guardar tus notas
frame-notes-refused-why = { $tracker } no pudo guardar tus notas: { $why }
frame-notes-saved = Notas guardadas
frame-connected = Conectado a { $tracker } como { $user }
frame-sign-in-stopped = El inicio de sesión en { $tracker } se detuvo antes de terminar.
frame-toast-hide-details = Ocultar detalles
frame-toast-details = Detalles
frame-toast-details-tip = Muestra qué falló, palabra por palabra, y cópialo
frame-forward = Adelante
frame-copy-magnet = Copiar magnet
frame-copy-link = Copiar enlace del torrent
frame-magnet-copied = Magnet copiado
frame-link-copied = Enlace copiado
frame-open-release-page = Abrir página del lanzamiento
frame-open-folder = Abrir carpeta
frame-copy-path = Copiar ruta
frame-path-copied = Ruta copiada
frame-mark-unwatched = Marcar sin ver desde aquí
frame-mark-watched = Marcar visto hasta aquí
frame-copy-title = Copiar título
frame-open-on-anilist = Abrir en AniList
frame-list-home-online = Cámbialo en cada lista conectada
frame-list-home-unmatched = Se guarda en este dispositivo: ningún tracker tiene esta serie
frame-list-home-not-carried = Se guarda en este dispositivo: tu tracker no tiene esta serie
frame-list-home-offline = Se guarda en este dispositivo hasta que conectes AniList o MyAnimeList
frame-moving-to = Pasando a { $list }
frame-moved-to = Pasada a { $list }
frame-plan-added = Añadiendo { $title } a tu lista Planeado
frame-plan-listed = { $title } ya está en tu lista
frame-delete-watched = { $kind ->
    [film] Eliminar películas vistas
   *[episode] Eliminar episodios vistos
}
frame-delete-all = { $count ->
    [one] { $kind ->
        [film] Eliminar la película
       *[episode] Eliminar el episodio
    }
   *[other] { $kind ->
        [film] Eliminar las { $count } películas
       *[episode] Eliminar los { $count } episodios
    }
}
frame-delete-all-unfollow =
    { $count ->
        [one] Eliminar y dejar de seguir
       *[other] Eliminar todo y dejar de seguir
    }
frame-series-gone = Esa serie ya no está
frame-delete-none-watched = No hay episodios vistos de { $title } en el disco
frame-delete-none = No hay nada de { $title } en el disco
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] { $count ->
            [one] { $count } película vista
           *[other] { $count } películas vistas
        }
       *[episode] { $count ->
            [one] { $count } episodio visto
           *[other] { $count } episodios vistos
        }
    }
   *[no] { $kind ->
        [film] { $count ->
            [one] { $count } película
           *[other] { $count } películas
        }
       *[episode] { $count ->
            [one] { $count } episodio
           *[other] { $count } episodios
        }
    }
}
frame-delete-extras = { $count ->
    [one] { $count } extra
   *[other] { $count } extras
}
frame-delete-and = { $first } y { $second }
frame-join-comma = { $first }, { $second }
frame-delete-heading = ¿Eliminar { $what } de { $title }?
frame-delete-base = Los archivos y sus subtítulos se moverán a la papelera, así que podrás recuperarlos ahí. Sus torrents se quitarán del cliente de torrents para que se puedan volver a descargar.
frame-delete-confirm = Mover a la papelera
frame-delete-unfollow-base =
    { $count ->
        [one] La suscripción { $names } también se quita, así que dejarán de descargarse episodios nuevos.
       *[other] Las suscripciones { $names } también se quitan, así que dejarán de descargarse episodios nuevos.
    }
frame-delete-unfollow-confirm = Eliminar y dejar de seguir
frame-delete-downloading =
    { $kind ->
        [film] La película sigue descargándose. Esa descarga se detiene y su archivo incompleto se elimina.
       *[episode] { $count ->
                [one] El episodio { $episodes } sigue descargándose. Esa descarga se detiene y su archivo incompleto se elimina.
               *[other] Los episodios { $episodes } siguen descargándose. Esas descargas se detienen y sus archivos incompletos se eliminan.
            }
    }
frame-delete-done = { $what } de { $title }, a la papelera
frame-delete-watched-done = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodios
}, { $size }, a la papelera
frame-delete-nothing = Nada que eliminar
frame-fix-not-drafted = Corregido, pero no se pudo redactar la incidencia
frame-fix-agent = Corregido. { $agent } lo está revisando y la incidencia se abrirá cuando termine
frame-fix-opening = Corregido. Abriendo la incidencia
frame-fix-not-saved = No se pudo guardar la corrección: { $error }
frame-fix-undone = { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
} se vuelven a leer por su nombre
frame-fix-done = Se corrigió cómo se { $count ->
    [one] lee { $count } archivo
   *[other] leen { $count } archivos
}
frame-report-failed = No se pudo redactar la incidencia: { $error }
frame-report-untriaged = La incidencia está abierta en tu navegador sin triaje. { $error }
frame-report-open = La incidencia está abierta en tu navegador, lista para enviar
frame-downloads-not-read = Sin leer.

## Main.qml
start-failed-title = Tu biblioteca no se abrió
start-failed-locked = Anibeam no tiene permiso para escribir en su carpeta de datos. Dale permiso y vuelve a intentarlo.
start-failed-full = El disco está lleno, libera algo de espacio e inténtalo de nuevo.
start-failed-unreadable = { -app-name } no pudo leer su biblioteca; inténtalo de nuevo o notifica la línea de abajo.
start-failed-retry = Reintentar
start-failed-quit = Salir
start-failed-copy = Copiar

## HomePage

home-title = Inicio
home-ago-minutes = hace { $count } min
home-ago-hours = hace { $count } h
home-ago-days = hace { $count } d
home-today = Hoy
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = d MMM
home-day-date-format = ddd d MMM
home-time-format = HH:mm
home-day-time-format = ddd HH:mm
home-no-date-yet = Aún sin fecha
home-unit-hours = h
home-unit-minutes = min
home-tile-season-span = T{ $season } { $span }
home-coming-up-title = Próximamente
home-coming-feed = Feed
home-coming-airing = En emisión
home-recently-aired = Emitidos recientemente
home-recently-aired-when = { $ago }, { $when }
home-recently-aired-meta = { $episode }, { $count } por ver
home-next-up-at = Siguiente, { $time }
home-unit-days-short = d
home-tile-estimated = estimado
home-tile-not-out = aún no ha salido
home-tile-downloading = descargando
home-out-not-downloaded = Aún sin descargar
home-continue = Continuar
home-continue-fact = { $count } series en curso
home-on-hold = En espera
home-on-hold-fact = { $count } series a las que volver
home-hero-open = Abrir { $title }
home-hero-min-left = faltan { $count } min
home-hero-previous = Serie anterior
home-hero-next = Siguiente serie
home-card-episode = Ep. { $number }
home-card-episode-season = T{ $season } ep. { $number }
home-card-episode-titled = { $episode }, { $title }
home-added = Añadidas recientemente
home-added-fact = { $count } series añadidas en las últimas 2 semanas
home-recommended = Recomendadas para ti
home-recommended-scope = Recomendadas de
home-recommended-all = Todo
home-recommended-in-library = En la biblioteca
home-recommended-on-list = En la lista
home-fresh = Empieza algo nuevo
home-fresh-fact = { $count } series sin empezar
home-failed-title = Inicio no se cargó

## Onboarding

onboarding-language = Idioma
onboarding-step-welcome = Bienvenida
onboarding-step-library = Tu biblioteca
onboarding-step-lists = Tu lista
onboarding-step-downloads = Descargas
onboarding-step-ready = Listo
onboarding-group-setup = Configuración
onboarding-scan-reading = Leyendo la carpeta
onboarding-scan-found =
    { $count ->
        [one] { $count } serie encontrada
       *[other] { $count } series encontradas
    }
onboarding-scan-starter-empty = Tu nueva carpeta está vacía por ahora
onboarding-scan-no-video = No se encontró ningún archivo de vídeo. Asegúrate de haber elegido la carpeta correcta.
onboarding-scan-your-shows = tus series
onboarding-scan-looking-up = Buscando { $what }
onboarding-scan-looking-up-tally = Buscando { $what } en segundo plano, { $posters } de { $count } encontradas
onboarding-scan-posters = Descargando carteles
onboarding-scan-posters-tally = Descargando carteles en segundo plano, { $posters } de { $count } encontrados
onboarding-scan-seasons = Buscando temporadas relacionadas
onboarding-scan-seasons-tally = Buscando temporadas relacionadas en segundo plano, { $posters } de { $count } encontradas
onboarding-choose-folder = Elige tu carpeta de anime
onboarding-step-later = Más tarde
onboarding-skip-setup = Saltar configuración
onboarding-title-welcome = Te damos la bienvenida a Anibeam
onboarding-title-library = ¿Dónde está tu anime?
onboarding-title-lists = Conecta tu lista de anime
onboarding-title-downloads = Cómo funcionan las descargas
onboarding-title-ready = Todo listo
onboarding-title-later = { $count ->
    [1] Listo, queda 1 cosa para después
    [2] Listo, quedan 2 cosas para después
    [3] Listo, quedan 3 cosas para después
   *[other] Listo, quedan { $count } cosas para después
}
onboarding-body-welcome = Anibeam reúne tu anime en un solo sitio. Encuentra las series de tu disco, las reproduce aquí mismo y mantiene AniList o MyAnimeList al día mientras ves.
onboarding-body-library = Elige la carpeta donde guardas tus series. Cada subcarpeta se convierte en una serie con su cartel, sus episodios y tu progreso. Anibeam solo lee tu carpeta y nunca mueve ni renombra archivos.
onboarding-body-lists = Inicia sesión una vez y cada episodio que termines se marcará en tu lista automáticamente. El inicio de sesión ocurre en tu navegador, así que Anibeam nunca ve tu contraseña.
onboarding-body-downloads = Sigue una serie en la página Descargas y los episodios nuevos se descargarán en tu biblioteca cuando se emitan. Para eso hacen falta dos cosas: una fuente donde buscar y un cliente de torrents con el que descargar.
onboarding-skip-step = Saltar por ahora
onboarding-get-started = Empezar
onboarding-open-app = Abrir Anibeam
onboarding-continue = Continuar
onboarding-payoff-library = Tu biblioteca
onboarding-payoff-plays = Reproductor integrado
onboarding-payoff-list = Tu lista, sincronizada
onboarding-payoff-episodes = Descargas automáticas
onboarding-films-too = También sirve una carpeta de películas: llámala Movies.
onboarding-choose-folder-button = Elegir carpeta
onboarding-no-folder = Aún no tengo carpeta
onboarding-starter-where = Crea una carpeta Anime en { $dir } y la añade.
onboarding-add-another = Añadir otra carpeta
onboarding-shelf-more = más
onboarding-preview-show = Tu serie
onboarding-preview-finished = Episodio 3 terminado aquí
onboarding-preview-on-list = En tu lista: 3 vistos
onboarding-search-title = Fuentes de descarga
onboarding-search-tab-rss = Feed de búsqueda RSS
onboarding-search-tab-list = Lista de fuentes
onboarding-search-rss-added = Se añadió { $name } como feed de búsqueda.
onboarding-search-terms-note = Condiciones: Anibeam no incluye fuentes
onboarding-search-ready = { $count ->
    [one] { $count } fuente lista para buscar.
   *[other] { $count } fuentes listas para buscar.
}
onboarding-pipe-source = Feed de fuentes
onboarding-pipe-client-auto = Cliente integrado
onboarding-pipe-client-existing = Tu qBittorrent
onboarding-pipe-client-none = Solo biblioteca local
onboarding-pipe-library = Tu biblioteca
onboarding-fetch-title = Cliente de torrents
onboarding-fetch-auto = Que se encargue Anibeam
onboarding-fetch-recommended = Recomendado
onboarding-fetch-existing = Ya uso qBittorrent
onboarding-fetch-none = Tengo mis propios archivos
onboarding-ready-library = Biblioteca
onboarding-ready-library-series = { $count ->
    [one] { $count } carpeta
   *[other] { $count } carpetas
}, { $series } series por ahora
onboarding-ready-library-empty = { $count ->
    [one] { $count } carpeta, vacía
   *[other] { $count } carpetas, vacías
} por ahora
onboarding-ready-library-scanning = { $count ->
    [one] { $count } carpeta
   *[other] { $count } carpetas
}, revisando
onboarding-ready-lists = Tu lista
onboarding-ready-lists-as = { $tracker }, como { $user }
onboarding-ready-downloads = Descargas
onboarding-ready-downloads-sources = { $sources ->
    [0] Aún no hay fuentes
    [one] { $sources } fuente
   *[other] { $sources } fuentes
}
onboarding-ready-downloads-opens = Los ajustes de descargas se abren a continuación
onboarding-ready-set-up = Configurar ahora

## Rail.qml

rail-home = Inicio
rail-library = Biblioteca
rail-airing = En emisión
rail-downloads = Descargas
rail-settings = Ajustes
rail-downloads-complete =
    { $count ->
        [one] Descargas: { $count } suscripción completa
       *[other] Descargas: { $count } suscripciones completas
    }
rail-settings-note = Ajustes: { $note }

## FixSheet.qml

fix-kind-episode = Episodio
fix-kind-opening = Opening
fix-kind-ending = Ending
fix-kind-preview = Avance
fix-kind-special = Especial
fix-kind-other = Otro
fix-reads-season-episode = Temporada { $season } episodio { $number }
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name } no pudo iniciar las correcciones. Pulsa Aplicar para intentarlo de nuevo.
fix-title = Corregir cómo se leen los archivos
fix-rescan = Releer carpeta
fix-rescan-started = Releyendo la carpeta
fix-filled-in = Rellenado
fix-fill-in = Rellenar
fix-column-file = Archivo
fix-column-reads-as = Se lee como
fix-column-should-be = Debería ser
fix-fixed = Corregido
fix-number-placeholder = N.º
fix-index-placeholder = Ninguno
fix-keep = Mantener la corrección
fix-leave-as-read = Dejar este archivo como se lee
fix-read-by-name = Volver a leer este archivo por su nombre
fix-report = Abrir una incidencia pública en GitHub
fix-close-unapplied =
    { $count ->
        [one] ¿Cerrar sin aplicar { $count } corrección?
       *[other] ¿Cerrar sin aplicar { $count } correcciones?
    }
fix-number-invalid = Antes hay que corregir un número en rojo
fix-close-anyway = Cerrar igualmente
fix-keep-editing = Seguir editando
fix-apply-count =
    { $count ->
        [one] Aplicar { $count } corrección
       *[other] Aplicar { $count } correcciones
    }

## MatchPanel.qml

match-matched-to = Reconocida como { $title }
match-applied = Reconocimiento aplicado
match-found-tvmaze = Serie encontrada en TVmaze
match-found-tmdb = Encontrada en TMDB
match-found-anilist = Encontrada en AniList
match-found-anilist-season = Encontrada en AniList, temporada { $season }
match-found-mal = Encontrada en MyAnimeList
match-sites-and = { $first } y { $next }
match-matched-on = Reconocida en { $sites }
match-provider-silent = { $provider } no respondió
match-title-walk = Reconocer, { $walk }
match-title = Reconocer
match-skip = Saltar
match-refresh-info = Actualizar info
match-refreshing = Actualizando { $title }
match-clear-confirm = Borrarlo: quita el enlace y el número de episodios fijado
match-clear = Borrar reconocimiento
match-cleared = Reconocimiento borrado
match-search-placeholder = Buscar en { $provider }
match-link-tvmaze = Pega un enlace de TVmaze o IMDb
match-link-tmdb = Pega un enlace de TMDB o IMDb
match-link-anilist = Pega un enlace de AniList o MyAnimeList
match-look-up = Buscar
match-searching = Buscando en { $provider }
match-type-more = Escribe al menos dos letras para buscar en { $provider }.
match-no-results = No se encontraron títulos en { $provider }.
watching-on-disk = En el disco
watching-on-anilist = En AniList
watching-not-in-library = No está en la biblioteca
watching-anilist-updated = AniList actualizado { $when }
watching-airing = En emisión
watching-next-in = Siguiente: { $title } en { $wait }
watching-episodes-waiting = Episodios pendientes
watching-up-to-date = Al día
watching-anilist-only = Solo en AniList
watching-summary-waiting =
    { $count ->
        [one] { $count } serie tiene episodios pendientes.
       *[other] { $count } series tienen episodios pendientes.
    }
watching-caught-up = Todo al día.
watching-start-watching = Empezar a ver
watching-play-next = Ver siguiente
watching-open-on-anilist = Abrir en AniList
watching-refreshing = Actualizando
watching-connect-title = AniList no está conectado
watching-connect-waiting = Esperando al navegador
watching-connect-anilist = Conectar AniList
watching-load-failed-title = La lista Viendo no se cargó
watching-planning-failed-title = La lista Planeado no se cargó
watching-empty-title = No hay nada en tu lista Viendo
watching-open-anilist = Abrir AniList
watching-planning-on-disk = { $count } en el disco

## LibraryPage.qml

library-hidden =
    { $count ->
        [one] { $count } serie oculta
       *[other] { $count } series ocultas
    }
library-hidden-sync-stops =
    { $count ->
        [one] { $count } serie oculta, y su sincronización con el tracker está en pausa
       *[other] { $count } series ocultas, y su sincronización con el tracker está en pausa
    }
library-unhidden =
    { $count ->
        [one] { $count } serie de vuelta, y se sincroniza otra vez
       *[other] { $count } series de vuelta, y se sincronizan otra vez
    }
library-undo = Deshacer
library-clearing-score =
    { $count ->
        [one] Borrando la nota de { $count } serie
       *[other] Borrando la nota de { $count } series
    }
library-rating =
    { $count ->
        [one] Puntuando { $count } serie con { $score }
       *[other] Puntuando { $count } series con { $score }
    }
library-moving =
    { $count ->
        [one] Pasando { $count } serie a { $list }
       *[other] Pasando { $count } series a { $list }
    }
library-rescanning =
    { $count ->
        [one] Releyendo { $count } serie
       *[other] Releyendo { $count } series
    }
library-finding-matches =
    { $count ->
        [one] Buscando correspondencia para { $count } serie
       *[other] Buscando correspondencia para { $count } series
    }
library-sort-last-viewed = Vistas recientemente
library-sort-downloaded = Descargadas recientemente
library-sort-title = Título
library-sort-progress = Progreso
library-sort-average-score = Nota media
library-sort-my-score = Mi nota
library-dir-a-to-z = De la A a la Z
library-dir-z-to-a = De la Z a la A
library-dir-oldest = Más antiguas primero
library-dir-newest = Más nuevas primero
library-dir-least-watched = Menos vistas primero
library-dir-most-watched = Más vistas primero
library-dir-lowest = Más bajas primero
library-dir-highest = Más altas primero
library-group-none = Nada
library-group-season = Temporada
library-group-type = Tipo
library-group-genre = Género
library-group-watch-state = Estado
library-empty-none = Tu biblioteca está vacía
library-empty-scanning = { $count ->
    [1] Buscando vídeos en tu carpeta
   *[other] Buscando vídeos en tus carpetas
}
library-empty-nothing = { $count ->
    [1] Aún no hay vídeos en esta carpeta
   *[other] Aún no hay vídeos en estas carpetas
}
library-empty-missing = { $count ->
    [1] Esta carpeta no está
   *[other] Estas carpetas no están
}
library-empty-guide = Primeros pasos
library-empty-add-folder = Añadir una carpeta
library-empty-get = Conseguir algo que ver
library-empty-airing = Explorar en emisión
library-empty-scan-again = Revisar de nuevo
library-empty-settings = Ajustes de biblioteca
library-empty-pick-folder = Elige una carpeta para tu biblioteca
library-tab-all = Todo
library-tab-series = Series
library-tab-movies = Películas
library-tab-watched = Vistas
library-tab-hidden = Ocultas
library-tab-on-my-list = En mi lista
library-tab-health = Estado de la biblioteca
library-tab-stats = Estadísticas
library-tab-fix-matches = Corregir coincidencias
library-count-movies =
    { $count ->
        [one] { $count } película
       *[other] { $count } películas
    }
library-count-watched = { $count } vistas
library-count-hidden = { $count } ocultas
library-count-series =
    { $count ->
        [one] { $count } serie
       *[other] { $count } series
    }
library-title = Biblioteca
library-all-genres = Todos los géneros
library-all-library = Toda la biblioteca
library-search-placeholder = Buscar títulos o carpetas
library-sort = Ordenar
library-group = Agrupar
library-display = Visualización
library-grid-style = Estilo de cuadrícula
library-grid-compact = Compacto
library-grid-comfortable = Cómodo
library-franchises-together = Franquicias juntas
library-watched-shows = Series vistas
library-franchise-releases =
    { $count ->
        [one] 1 entrega
       *[other] { $count } entregas
    }
library-franchise-meta = Franquicia
library-load-failed-title = La biblioteca no se cargó
library-no-matches = Sin resultados para "{ $query }"
library-none-in-genre =
    { $what ->
        [series] No hay series de { $genre } aquí
        [films] No hay películas de { $genre } aquí
        [watched] No hay series vistas de { $genre } aquí
        [hidden] No hay series ocultas de { $genre } aquí
       *[shows] No hay series de { $genre } aquí
    }
library-none-here =
    { $what ->
        [series] No hay series aquí
        [films] No hay películas aquí
        [watched] No hay series vistas aquí
        [hidden] No hay series ocultas aquí
       *[shows] No hay series aquí
    }
library-clear-search = Borrar búsqueda
library-show-all = Mostrar todo
library-picked = { $count } seleccionadas
library-pick-all = Todo
library-pick-all-tip = Seleccionar todas las tarjetas visibles (Ctrl+A)
library-unhide = Mostrar
library-hide = Ocultar
library-rate = Puntuar
library-rate-tip = Aplicar una nota a cada serie seleccionada en todos los trackers conectados
library-needs-tracker = Necesita un tracker conectado y una serie reconocida
library-move-to-list = Pasar a lista
library-rescan = Releer
library-find-match = Reconocer
library-find-match-tip = Buscar una coincidencia para cada selección sin reconocer
library-all-matched = Todas las series seleccionadas ya están reconocidas

## MetadataPage.qml

metadata-title = Info de la serie
metadata-filter-all = Todo { $count }
metadata-filter-series = Series { $count }
metadata-filter-films = Películas { $count }
metadata-filter-missing = Registradas antes { $count }
metadata-scan-started = Revisión iniciada
metadata-sort-added = Añadidas
metadata-sort-season = Temporada
metadata-sort-a-to-z = De la A a la Z
metadata-section-unmatched = Sin reconocer
metadata-section-missing = Registradas antes
metadata-section-incomplete = Faltan episodios
metadata-section-empty = Sin descargar
metadata-section-airing = En emisión
metadata-section-complete = Completas
metadata-no-info = Aún sin info de la serie
metadata-state-aired = { $have } de { $aired } emitidos
metadata-state-of = { $have } de { $expected }
metadata-state-of-extra = { $have } de { $expected } +{ $extra }
metadata-detail-none-aired = Ninguno de los { $aired } episodios emitidos está en el disco
metadata-detail-aired = { $have } de { $aired } emitidos en el disco
metadata-detail-aired-missing = { $have } de { $aired } emitidos en el disco, faltan { $missing }
metadata-detail-none = Ninguno de los { $expected } episodios está en el disco
metadata-detail-missing = { $have } de { $expected } en el disco, faltan { $missing }
metadata-walk-position = { $at } de { $total }
metadata-walk-done = Esa era la última
metadata-walk-left =
    { $count ->
        [one] Queda 1 en Sin reconocer
       *[other] Quedan { $count } en Sin reconocer
    }
metadata-next-in = Siguiente en { $wait }
metadata-files-of = { $have } de { $expected }
metadata-files-on-disk = Archivos en el disco
metadata-forgot = { $title } olvidada
metadata-refreshed-failed = { $refreshed } actualizadas, { $failed } no se pudieron actualizar
metadata-refreshed =
    { $count ->
        [one] { $count } serie actualizada
       *[other] { $count } series actualizadas
    }
metadata-found =
    { $count ->
        [one] { $count } serie encontrada
       *[other] { $count } series encontradas
    }
metadata-found-some-left =
    { $count ->
        [one] { $count } serie encontrada, { $unmatched } aún sin reconocer
       *[other] { $count } series encontradas, { $unmatched } aún sin reconocer
    }
metadata-found-nothing = Nada nuevo encontrado, { $unmatched } aún sin reconocer
metadata-all-recognised = Todas las series están reconocidas
metadata-count =
    { $count ->
        [one] { $count } serie
       *[other] { $count } series
    }
metadata-search-placeholder = Filtrar títulos
metadata-find-rest = Buscar el resto
metadata-find-rest-started = Buscando las carpetas que Anibeam aún no conoce
metadata-find-rest-tip = Busca cada carpeta sin reconocer en los sitios de metadatos, en el orden fijado en Ajustes
metadata-refresh-all = Actualizar todo
metadata-refresh-all-started = Actualizando la info de todas las series
metadata-refresh-all-tip = Vuelve a descargar los metadatos de cada serie reconocida
metadata-crawling = Buscando vínculos de franquicia
metadata-crawl-progress = { $done } de { $total }
metadata-load-failed-title = La info de las series no se cargó
metadata-empty-scanned-title = Aún no se encontró nada en tus carpetas
metadata-no-matches = Sin resultados para "{ $query }"
metadata-nothing-under =
    { $filter ->
        [Series] Nada en Series
        [Movies] Nada en Películas
        [MissingFiles] Nada en Incompletas
       *[other] Nada en { $filter }
    }
metadata-scan-all = Revisar todo
metadata-add-folder = Añadir una carpeta
metadata-clear-search = Borrar búsqueda
metadata-show-all = Mostrar todo
metadata-refreshing = Actualizando { $title }
metadata-refresh-tip = Volver a descargar la info de esta serie
metadata-forget-armed = Quitarla
metadata-forget-confirm-tip = Haz clic otra vez para quitar esta serie y su historial de Anibeam
metadata-forget-tip = La carpeta ya no está en el disco: quita esta serie y su historial de Anibeam

## AiringPage.qml

airing-title = En emisión
airing-sort-popular = Popularidad
airing-sort-score = Nota
airing-sort-trending = Tendencia
airing-sort-favourites = Favoritos
airing-sort-soonest = Próximo episodio
airing-sort-aired = Episodios emitidos
airing-sort-episodes = Número de episodios
airing-sort-start = Fecha de inicio
airing-sort-duration = Duración del episodio
airing-sort-title = Título
airing-dir-most-popular = Más populares primero
airing-dir-least-popular = Menos populares primero
airing-dir-lowest = Más bajas primero
airing-dir-highest = Más altas primero
airing-dir-least-trending = Menos tendencia primero
airing-dir-most-trending = Más tendencia primero
airing-dir-fewest = Menos primero
airing-dir-most = Más primero
airing-dir-soonest = Más próximas primero
airing-dir-latest = Más lejanas primero
airing-dir-oldest = Más antiguas primero
airing-dir-newest = Más nuevas primero
airing-dir-shortest = Más cortas primero
airing-dir-longest = Más largas primero
airing-dir-a-to-z = De la A a la Z
airing-dir-z-to-a = De la Z a la A
airing-season =
    { $season ->
        [Winter] Invierno { $year }
        [Spring] Primavera { $year }
        [Summer] Verano { $year }
        [Fall] Otoño { $year }
       *[other] { $season } { $year }
    }
airing-ago-minutes = hace { $minutes } min
airing-ago-hours = hace { $hours } h
airing-ago-days = hace { $days } d
airing-episode-out = { $episode } salió { $ago }
airing-no-date = Aún sin fecha
airing-in-library = En la biblioteca
airing-out-today =
    { $count ->
        [one] { $count } episodio sale hoy
       *[other] { $count } episodios salen hoy
    }
airing-dismissed-one = { $title } no volverá a aparecer aquí
airing-dismissed =
    { $count ->
        [one] { $count } serie no volverá a aparecer aquí
       *[other] { $count } series no volverán a aparecer aquí
    }
airing-planned-already-one = { $title } ya está en tu lista
airing-planned-already-all = Ya están todas en tu lista
airing-planned =
    { $count ->
        [one] Añadiendo { $count } serie a tu lista Planeado
       *[other] Añadiendo { $count } series a tu lista Planeado
    }
airing-planned-some-already =
    { $count ->
        [one] Añadiendo { $count } serie a tu lista Planeado ({ $already } ya estaban en ella)
       *[other] Añadiendo { $count } series a tu lista Planeado ({ $already } ya estaban en ella)
    }
airing-play-next = Ver siguiente
airing-plan-to-watch = Quiero verlo
airing-get-more-episodes = Obtener más episodios
airing-get-episodes = Obtener episodios
airing-open-on-anilist = Abrir en AniList
airing-not-interested = No me interesa
airing-not-interested-count = { $count } no interesan
airing-not-interested-tip = Las series que marcaste como no interesa, en Ajustes
airing-refreshing = Actualizando
airing-pick-season = Elegir otra temporada
airing-filter-all = Todo
airing-filter-lists = En mis listas
airing-filter-library = En mi biblioteca
airing-hide-lists = Ocultar mis listas
airing-hide-lists-tip = Omitir las series de tus listas de AniList o MAL
airing-hide-library = Ocultar mi biblioteca
airing-hide-library-tip = Omitir las series de las que tienes episodios
airing-out-now = Disponibles
airing-out-last-day =
    { $count ->
        [one] { $count } episodio en las últimas 24 horas
       *[other] { $count } episodios en las últimas 24 horas
    }
airing-out-fewer = Menos
airing-out-all = Todos { $count }
airing-sort = Ordenar
airing-load-failed-title = No se pudo llegar a AniList
airing-reading-title = Cargando series en emisión
airing-nothing-now = Ahora mismo no se emite nada
airing-nothing-for = No se emite nada en { $season }
airing-nothing-read = Aún no se ha cargado nada
airing-hides-empty-title = Tus filtros ocultan todo lo de aquí
airing-lists-empty-title = Nada de esto está en tus listas
airing-library-empty-title = Nada de esto está en tu biblioteca
airing-show-everything = Mostrar todo
airing-picked = { $count } seleccionadas
airing-undo = Deshacer
airing-season-name =
    { $season ->
        [Winter] Invierno
        [Spring] Primavera
        [Summer] Verano
        [Fall] Otoño
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = ddd d MMM, HH:mm
episode-row-date-upcoming-format = ddd d MMM
episode-row-date-format = d MMM yyyy
episode-row-mark-unwatched-tip = { $state }. Haz clic para marcar sin ver desde aquí
episode-row-mark-watched-tip = { $state }. Haz clic para marcar visto hasta aquí
episode-row-next-up = Siguiente
episode-row-versions =
    { $count ->
        [one] { $count } versión
       *[other] { $count } versiones
    }
episode-row-versions-tip =
    { $count ->
        [one] El mismo episodio de { $count } lanzamiento. Haz clic para elegir cuál se reproduce
       *[other] El mismo episodio de { $count } lanzamientos. Haz clic para elegir cuál se reproduce
    }
episode-row-downloading = Descargando { $percent } %
episode-row-get = Obtener episodio
episode-row-predicted = Previsto
episode-row-extra = Extra
episode-row-resume = Reanudar en { $time }

## EpisodeCubes.qml

episode-cubes-one = Un episodio
episode-cubes-range =
    { $count ->
        [one] { $count } episodio, { $first } a { $last }
       *[other] { $count } episodios, { $first } a { $last }
    }
episode-cubes-tip = Episodio { $number }: { $state }

## EpisodesPane.qml

episodes-pane-extras =
    { $count ->
        [one] { $count } extra
       *[other] { $count } extras
    }
episodes-pane-unmatched =
    { $count ->
        [one] { $count } archivo sin reconocer
       *[other] { $count } archivos sin reconocer
    }
episodes-pane-on-disk = En el disco
episodes-pane-not-on-disk = No está en el disco
episodes-pane-season = T{ $season }
episodes-pane-get-tip = Obtener episodio { $number }
episodes-pane-none-on-disk = No hay episodios en el disco
episodes-pane-get-episodes = Obtener episodios
episodes-pane-change-match = Cambiar reconocimiento
episodes-pane-refreshing = Actualizando { $title }

## ShowDetail.qml

show-detail-not-in-library = Esta carpeta aún no está en la biblioteca. Cuando una revisión la encuentre, aquí aparecerán su cartel y sus episodios.
show-detail-film-on-disk = La película está en el disco.
show-detail-film-not-on-disk = La película aún no está en el disco.
show-detail-complete-line = Terminó de emitirse y están aquí los { $total } episodios. No vendrá nada más, así que la suscripción ya no tiene nada que hacer.
show-detail-finished = Terminó de emitirse.
show-detail-airing = En emisión.
show-detail-have-of-total = { $have } de { $total } episodios aquí.
show-detail-have =
    { $count ->
        [one] { $count } episodio aquí.
       *[other] { $count } episodios aquí.
    }
show-detail-next-predicted =
    { $count ->
        [one] { $span } está previsto en { $wait }.
       *[other] { $span } están previstos en { $wait }.
    }
show-detail-next-airs =
    { $count ->
        [one] { $span } se emite en { $wait }.
       *[other] { $span } se emiten en { $wait }.
    }
show-detail-missing =
    { $count ->
        [one] El episodio { $list } no está aquí.
       *[other] Los episodios { $list } no están aquí.
    }
show-detail-missing-more = Los episodios { $list } y { $more } más no están aquí.
show-detail-downloaded = Descargado
show-detail-downloading = Descargando { $percent } %
show-detail-taken-adding = Lo toma la regla, añadiendo
show-detail-taken = Lo toma la regla
show-detail-left-out = Lo descarta la regla
show-detail-subscribed-reading = Suscrito. qBittorrent está leyendo el feed.
show-detail-taken-moving = La regla toma { $taken } de { $releases ->
        [one] { $releases } lanzamiento
       *[other] { $releases } lanzamientos
    } del feed; { $moving ->
        [one] { $moving } se está descargando
       *[other] { $moving } se están descargando
    } abajo.
show-detail-taken-held = La regla toma { $taken } de { $releases ->
        [one] { $releases } lanzamiento
       *[other] { $releases } lanzamientos
    } del feed; { $torrents ->
        [one] { $torrents } torrent está
       *[other] { $torrents } torrents están
    } en el cliente.
show-detail-taken-adding-line = La regla toma { $taken } de { $releases ->
        [one] { $releases } lanzamiento
       *[other] { $releases } lanzamientos
    } del feed; qBittorrent { $taken ->
        [one] lo está añadiendo.
       *[other] los está añadiendo.
    }
show-detail-feed-holds-nothing = El feed aún no tiene lanzamientos. Los que encajen se descargarán automáticamente en cuanto aparezcan.
show-detail-nothing-fits = Aún no hay nada en el feed que encaje con la regla. Los lanzamientos que encajen se descargarán automáticamente en cuanto aparezcan.
show-detail-complete = Completa
show-detail-open-in-library = Abrir en la biblioteca
show-detail-feed-finds-nothing = Este feed no encuentra nada
show-detail-feed-empty-query = Busca “{ $query }” en { $source }, que no devolvió resultados, así que nada nuevo puede encajar con la regla. Una búsqueda más corta suele dar resultados; las palabras quitadas pueden quedarse en la regla.
show-detail-feed-empty = Busca en { $source }, que no devolvió resultados, así que nada nuevo puede encajar con la regla. Una búsqueda más corta suele dar resultados; las palabras quitadas pueden quedarse en la regla.
show-detail-feed-empty-earlier = qBittorrent aún muestra lo que encontró una versión anterior de este feed.
show-detail-repairing = Reparando
show-detail-repair = Reparar
show-detail-unsubscribe = Cancelar suscripción
show-detail-remove-torrents =
    { $count ->
        [one] Quitar el torrent
       *[other] Quitar { $count } torrents
    }
show-detail-searches = Busca
show-detail-quoted = “{ $words }”
show-detail-whole-feed = todo el feed
show-detail-from = De
show-detail-rule = Regla
show-detail-rule-unfollowable = No puede obtener episodios nuevos: su fuente responde a búsquedas pero no tiene feed
show-detail-rule-active = Activa
show-detail-keeps = Conserva
show-detail-keeps-value = lanzamientos con “{ $words }”
show-detail-drops = Descarta
show-detail-drops-value = lanzamientos con { $words }
show-detail-or = { $first } o { $second }
show-detail-last-took = Último tomado
show-detail-saves-to = Guarda en
show-detail-folder = Carpeta
show-detail-in-the-feed = En el feed
show-detail-feed-reading = Leyendo el feed.
show-detail-feed-is-empty = El feed está vacío.
show-detail-read-again = Volver a leer
show-detail-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeders
    }
show-detail-download = Descargar
show-detail-torrents = Torrents
show-detail-torrents-waiting = Esperando a que qBittorrent añada lo que toma la regla.
show-detail-torrents-none = No hay torrents en el cliente para esta carpeta.
show-detail-episode-code = T{ $season }E{ $number }
show-detail-source-host = { $source } ({ $host })

## SeriesPage.qml

series-trackers-both = { $first } y { $second }
series-count-cleared = Número de episodios borrado
series-count-set = Fijado en { $count } episodios
series-held-one-undated = Episodio { $first } aún sin fecha
series-held-range-undated = Episodios { $first } a { $last } aún sin fecha
series-held-one-due = Episodio { $first } previsto para { $when }
series-held-range-due = Episodios { $first } a { $last } previstos para { $when }
series-held-month-format = MMMM 'de' yyyy
series-fix-schedule = Episodios y fechas
series-fix-files = Archivos
series-fix-rescan-folder = Releer carpeta
series-fix-match = Reconocer
series-find-match = Reconocer
series-rescan-show = Releer serie
series-open-in-show-info = Abrir en Info de la serie
series-delete-done =
    { $kind ->
        [film] { $count ->
            [one] { $count } película movida a la papelera
           *[other] { $count } películas movidas a la papelera
        }
        [episode] { $count ->
            [one] { $count } episodio movido a la papelera
           *[other] { $count } episodios movidos a la papelera
        }
       *[file] { $count ->
            [one] { $count } archivo movido a la papelera
           *[other] { $count } archivos movidos a la papelera
        }
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] { $count ->
            [one] { $count } película movida a la papelera en { $device }
           *[other] { $count } películas movidas a la papelera en { $device }
        }
        [episode] { $count ->
            [one] { $count } episodio movido a la papelera en { $device }
           *[other] { $count } episodios movidos a la papelera en { $device }
        }
       *[file] { $count ->
            [one] { $count } archivo movido a la papelera en { $device }
           *[other] { $count } archivos movidos a la papelera en { $device }
        }
    }
series-delete-picked =
    { $kind ->
        [film] { $count ->
            [one] { $count } película seleccionada.
           *[other] { $count } películas seleccionadas.
        }
        [episode] { $count ->
            [one] { $count } episodio seleccionado.
           *[other] { $count } episodios seleccionados.
        }
       *[file] { $count ->
            [one] { $count } archivo seleccionado.
           *[other] { $count } archivos seleccionados.
        }
    }
series-delete-move-picked =
    { $kind ->
        [film] { $count ->
            [one] Mover { $count } película a la papelera
           *[other] Mover { $count } películas a la papelera
        }
        [episode] { $count ->
            [one] Mover { $count } episodio a la papelera
           *[other] Mover { $count } episodios a la papelera
        }
       *[file] { $count ->
            [one] Mover { $count } archivo a la papelera
           *[other] Mover { $count } archivos a la papelera
        }
    }
series-delete-move-picked-on =
    { $kind ->
        [film] { $count ->
            [one] Mover { $count } película a la papelera en { $device }
           *[other] Mover { $count } películas a la papelera en { $device }
        }
        [episode] { $count ->
            [one] Mover { $count } episodio a la papelera en { $device }
           *[other] Mover { $count } episodios a la papelera en { $device }
        }
       *[file] { $count ->
            [one] Mover { $count } archivo a la papelera en { $device }
           *[other] Mover { $count } archivos a la papelera en { $device }
        }
    }
series-delete-click = Haz clic en los archivos que quieras eliminar.
series-delete-move = Mover a la papelera
series-delete-move-on = Mover a la papelera en { $device }
series-pick-none = Ninguno
series-pick-all = Todos
series-rescan-started = Relectura iniciada
series-rated = Nota { $score }
series-rated-cleared = Nota borrada
series-score-not-saved = No se pudo guardar la nota.
series-still-downloading-plays = { $episode } aún se está descargando. Se reproducirá cuando termine la descarga.
series-open-downloads = Abrir Descargas
series-format-series = Serie
series-tracker-refused = { $tracker } rechazó la actualización
series-tracker-refused-why = { $tracker } rechazó la actualización: { $why }
series-tracker-check-accounts = { $list }. Revisa la conexión en Ajustes > Cuentas.
series-watched-up-to = Visto hasta { $episode }
series-unwatched-from = Sin ver desde { $episode }
series-undo = Deshacer
series-play-downloading = Descargando episodio { $number }
series-play-downloading-unnumbered = Descargando episodio
series-play-continue = Continuar
series-play-again = Volver a ver
series-play-continue-episode = Continuar episodio { $number }
series-play-next-season = Continuar con la siguiente temporada
series-play-again-from = Volver a ver desde el episodio { $number }
series-play-episode = Ver episodio { $number }
series-stop-rewatching = Dejar de repetir
series-page-not-tracked = Sin seguimiento
series-not-tracked-on-disk =
    { $count ->
        [one] Sin seguimiento, { $count } episodio en el disco
       *[other] Sin seguimiento, { $count } episodios en el disco
    }
series-watched = { $count } vistos
series-watched-of = { $watched } de { $total } vistos
series-watched-of-estimate = { $watched } de { $total }+ vistos
series-facts-episodes-estimate =
    { $count ->
        [one] { $count } episodio+
       *[other] { $count } episodios+
    }
series-facts-each = { $runtime } cada uno
series-facts-on-disk = { $count } en el disco
series-facts-details = Detalles
series-facts-hide-details = Ocultar detalles
series-next = Siguiente: { $episode }
series-episodes-downloading =
    { $count ->
        [one] { $count } episodio descargándose
       *[other] { $count } episodios descargándose
    }
series-all-watched = Todo visto
series-no-poster = Sin cartel
series-next-season-span = T{ $season } { $span }
series-next-predicted = { $span } previsto para el { $date }, en { $wait }
series-next-date-format = ddd d MMM
series-next-airs =
    { $count ->
        [one] { $span } se emite en { $wait }
       *[other] { $span } se emiten en { $wait }
    }
series-downloading-episodes =
    { $count ->
        [one] Descargando { $count } episodio
       *[other] Descargando { $count } episodios
    }
series-downloading-film = Descargando
series-count-season-ends = La temporada { $season } termina en el episodio { $number }
series-count-ends = Termina en el episodio { $number }
series-count-gave-way = Fijaste { $count } episodios, lo que ya no se aplica
series-count-set-by-you = { $line }, fijado por ti
series-change = Cambiar
series-get-episodes = Obtener episodios
series-your-score = Tu nota { $score }
series-rate = Puntuar
series-page-average-score = Nota media { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = { $votes } votos
series-page-mal = MyAnimeList { $score }
series-add-to-list = Añadir a una lista
series-page-rewatched =
    { $count ->
        [one] Vista otra vez { $count } vez
       *[other] Vista otra vez { $count } veces
    }
series-your-notes = Tus notas
series-studio = Estudio
series-open-anilist = Abrir en AniList
series-open-mal = Abrir en MyAnimeList
series-add-notes = Añadir notas
series-unhide = Mostrar
series-show-title-text = Mostrar el título como texto
series-show-logo = Mostrar el logo
series-hide = Ocultar
series-hidden-toast = { $title } se oculta aquí y Anibeam deja de sincronizarla con AniList y MyAnimeList
series-unhidden-toast = { $title } ha vuelto y se sincroniza otra vez
series-quick-fix = Arreglo rápido
series-film = Película
series-film-watched = Vista
series-film-not-started = Aún no vista
series-film-mark-watched = Marcar como vista
series-film-mark-unwatched = Marcar como no vista
series-episodes = Episodios
series-extras = Openings, endings y más
series-extras-openings = Openings
series-extras-endings = Endings
series-extras-previews = Avances y tráileres
series-extras-specials = Especiales
series-extras-other = Otros
series-extras-group = { $kind }, { $count }
series-extra-files = Archivos de más
series-synopsis = Sinopsis
series-other-titles = Otros títulos
series-less = Menos
series-more = Más
series-match = Reconocer
series-naming-title = Nombres que se reconocen
series-fix-how-files-read = Corregir cómo se leen los archivos
series-characters = Personajes
series-related-filling = Aún completándose desde AniList.
series-stills-hide = Ocultar miniaturas
series-stills-show = Mostrar miniaturas
series-tab-seasons = Temporadas y relacionados
series-seasons = Temporadas
series-relations = Relacionados
series-seasons-here = Estás aquí
series-relations-joins = Conectado con { $title }
series-seasons-none = No hay temporadas ni relacionados en AniList
series-tags = Etiquetas
series-hide-spoilers = Ocultar spoilers
series-spoilers = Spoilers
series-all-tags = Todas las etiquetas
series-tag = { $name }, { $rank } %
series-recommendations = Recomendaciones
series-relation-owned = En tu biblioteca
series-relation-unreleased = Aún sin estrenar
series-relation-on-anilist = En AniList
series-score-saved = Nota guardada
series-score-cleared = Nota borrada

## GetShow.qml

get-show-the-client = el cliente de torrents
get-show-group-batch = Lote de { $group }
get-show-run = { $first } a { $last }
get-show-episodes =
    { $count ->
        [one] Episodio { $list }
       *[other] Episodios { $list }
    }
get-show-episodes-inline =
    { $count ->
        [one] episodio { $list }
       *[other] episodios { $list }
    }
get-show-sending-to = Enviando a { $client }
get-show-go =
    { $count ->
        [one] Obtener { $count } episodio
       *[other] Obtener { $count } episodios
    }
get-show-go-replace =
    { $count ->
        [one] Obtener { $count } episodio y reemplazar
       *[other] Obtener { $count } episodios y reemplazar
    }
get-show-go-subscribe =
    { $count ->
        [one] Obtener { $count } episodio y suscribirse
       *[other] Obtener { $count } episodios y suscribirse
    }
get-show-go-replace-subscribe =
    { $count ->
        [one] Obtener { $count } episodio, reemplazar y suscribirse
       *[other] Obtener { $count } episodios, reemplazar y suscribirse
    }
get-show-subscribe = Suscribirse a episodios nuevos
get-show-nothing-new = Nada nuevo que obtener
get-show-pick-episode = Elige un episodio
get-show-replace-off = Desactivado. Los archivos seleccionados para { $episodes } se omiten porque ya están en tu biblioteca. Actívalo para reemplazarlos.
get-show-replace-on = Los archivos que ya tienes de { $episodes } se moverán a la papelera cuando terminen las nuevas descargas.
get-show-replace-on-the-way =
    { $count ->
        [one] { $episodes } se está descargando ahora: esa descarga se cancelará y sus archivos parciales se moverán a la papelera.
       *[other] { $episodes } se están descargando ahora: esas descargas se cancelarán y sus archivos parciales se moverán a la papelera.
    }
get-show-kind-on-demand = Se inicia cuando una búsqueda lo necesita
get-show-kind-rss-search = Búsqueda RSS
get-show-kind-rss-feed = Feed RSS
get-show-kind-json-search = Búsqueda JSON
get-show-kind-indexer-search = Búsqueda en indexador
get-show-ready = Lista
get-show-running = En marcha
get-show-not-running = Detenida
get-show-switched-off = Desactivada
get-show-show-releases = Ver lanzamientos
get-show-show-releases-on = Ver lanzamientos en { $name }
get-show-try-again = Reintentar
get-show-searching = Buscando
get-show-searching-source = Buscando en { $name }
get-show-searching-elapsed = { $label }, { $seconds } s
get-show-releases =
    { $count ->
        [one] { $count } lanzamiento
       *[other] { $count } lanzamientos
    }
get-show-releases-covered =
    { $count ->
        [one] { $count } lanzamiento, cubre { $cover } de { $total } episodios
       *[other] { $count } lanzamientos, cubren { $cover } de { $total } episodios
    }
get-show-on-your-list = En tu lista
get-show-plan-to-watch = Quiero verlo
get-show-on-your-list-tip = Está en tu lista
get-show-plan-to-watch-tip = Ponerla en tu lista Planeado
get-show-open-series-tip = La página de la serie: sus detalles, episodios y reproducción
get-show-about = Sobre la serie
get-show-about-tip = La página de la serie: su historia, series relacionadas y tráiler
get-show-next-in = Episodio { $number } en { $wait }
get-show-airing = En emisión
get-show-finished = Finalizada
get-show-total-episodes = { $count } episodios
get-show-downloading-episodes =
    { $count ->
        [one] Descargando { $count } episodio
       *[other] Descargando { $count } episodios
    }
get-show-downloading-torrents =
    { $count ->
        [one] Descargando { $count } torrent
       *[other] Descargando { $count } torrents
    }
get-show-in-library = En tu biblioteca
get-show-not-in-library = No está en tu biblioteca
get-show-downloading = Descargando
get-show-stop-all = Detener todo
get-show-start-all = Iniciar todo
get-show-stop-all-tip = Detener todas las descargas de esta serie; lo que tienen se queda
get-show-start-all-tip = Reanudar todas las descargas de esta serie
get-show-cancel-all = Cancelar todo
get-show-cancel-all-tip = Cancelar todas las descargas de esta serie y mover lo que escribieron a la papelera
get-show-sources = Fuentes disponibles
get-show-check-again = Volver a comprobar
get-show-check-again-tip = Pregunta a cada proveedor bajo demanda si está en marcha. No inicia nada.
get-show-search-source = Buscar en { $name }
get-show-release-list = Todos los lanzamientos en lista
get-show-your-library = Tu biblioteca
get-show-library-on-disk = { $have } de { $total } en el disco
get-show-library-downloading = { $count } descargándose
get-show-library-nothing = Aún nada
get-show-row-batch = { $group }, lote
get-show-batch-unlisted = episodios sin listar, toda la serie por su título, un torrent
get-show-nothing-new-picked = No hay nada nuevo seleccionado
get-show-nothing-picked = No hay nada seleccionado
get-show-pick-provider = Elige un proveedor
get-show-plan-line = { $episodes } de { $groups } en { $source }.
get-show-and = { $first } y { $second }
get-show-not-on-host = No está en { $device }
get-show-host-has =
    { $count ->
        [one] { $device } ya tiene { $episodes }.
       *[other] { $device } ya tiene { $episodes }.
    }
get-show-library-has =
    { $count ->
        [one] Tu biblioteca ya tiene { $episodes }.
       *[other] Tu biblioteca ya tiene { $episodes }.
    }
get-show-together = en total
get-show-torrents-unit =
    { $count ->
        [one] torrent
       *[other] torrents
    }
get-show-replace = Reemplazar episodios que ya tienes
get-show-sequential = Descargar en orden
get-show-sequential-on = Activado: cada torrent nuevo descarga sus piezas desde el principio, así que los primeros episodios terminan antes y puedes verlos mientras se descarga el resto. Algo más lento en total.
get-show-sequential-off = Desactivado: el cliente descarga las piezas en el orden en que las ofrece el enjambre.
get-show-rolling = Descargas escalonadas
get-show-rolling-on = Activado: se descargarán { $count } episodios ahora, y al terminar uno empieza el siguiente.
get-show-rolling-on-delete = Activado: se descargarán { $count } episodios ahora, y al terminar uno empieza el siguiente. Los episodios vistos se eliminan automáticamente.
get-show-rolling-off = Desactivado: todos los episodios seleccionados se descargan a la vez.
get-show-follow-off = Desactivado: los episodios nuevos aparecen aquí como huecos y nada se descarga automáticamente.
get-show-follow-no-feed = { $source } no tiene feed que seguir, así que los episodios nuevos no pueden descargarse automáticamente desde ahí.
get-show-follow-pick-group = Elige antes un grupo: una suscripción sigue un grupo y una calidad.
get-show-follow-batch-only = { $group } solo tiene un lote aquí, así que no hay feed de episodios sueltos al que suscribirse.
get-show-follow-on = Activado: un feed de { $feed } en { $source }. Los episodios nuevos se descargan automáticamente cuando aparecen.
get-show-confirm =
    { $count ->
        [one] { $episodes } se está descargando ahora. Reemplazarlo cancelará esa descarga y moverá sus archivos parciales a la papelera.
       *[other] { $episodes } se están descargando ahora. Reemplazarlos cancelará esas descargas y moverá sus archivos parciales a la papelera.
    }
get-show-confirm-go = Cancelar y reemplazar
get-show-state-error = Error
get-show-state-files-missing = Faltan archivos
get-show-state-stopped = Detenida
get-show-state-waiting-peers = Esperando pares
get-show-state-metadata = Obteniendo metadatos
get-show-state-queued = En cola
get-show-state-checking = Comprobando archivos
get-show-state-allocating = Reservando espacio
get-show-state-moving = Moviendo archivos
get-show-state-waiting = Esperando
get-show-a-batch = Un lote
get-show-no-group = Grupo no indicado en el nombre
get-show-likely = probablemente { $source }
get-show-tracker = tracker { $tracker }
get-show-not-known = Aún no se sabe
get-show-bytes-of = { $done } de { $size }
get-show-speed-down = { $speed }/s bajada
get-show-time-left = faltan { $wait }
get-show-stopping = Deteniendo
get-show-starting = Iniciando
get-show-stop = Detener
get-show-start-tip = Reanudar la descarga
get-show-stop-tip = Dejar de descargar; se conserva lo descargado
get-show-cancelling = Cancelando
get-show-cancel-tip = Cancelar esta descarga y mover lo que escribió a la papelera
get-show-episode-order = Descargar en orden de episodios
get-show-episode-order-on = Activado: las piezas llegan desde el principio de cada archivo, así que los primeros episodios terminan antes.
get-show-cube-skipped = Episodio { $number }: omitido
get-show-cube-done = Episodio { $number }: hecho
get-show-cube-percent = Episodio { $number }: { $percent } %
get-show-fact-torrent = Torrent
get-show-fact-release = Lanzamiento
get-show-fact-from = De
get-show-fact-saving-to = Guardando en
get-show-span-counting = Contando
get-show-span-unknown = { $runs }?
get-show-span-episodes = Episodios { $runs }
get-show-cube-no-release = Episodio { $number }: sin lanzamiento de { $group }
get-show-seeders = { $count } seeders
get-show-cube-on-disk = ya está en el disco, haz clic para reemplazarlo
get-show-cube-downloading = descargándose ahora, haz clic para reemplazarlo
get-show-extra-complete-series = Serie completa
get-show-extra-multi-season = Varias temporadas
get-show-extra-ova = OVA
get-show-extra-ovas = OVAs
get-show-extra-specials = Especiales
get-show-extra-movie = Película
get-show-extra-movies = Películas
get-show-extra-extras = Extras
get-show-extra-ep = Ep. { $runs }
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +más
get-show-other-zero = { $title } 0
get-show-span-note-plus = + { $items }
get-show-extra-count =
    { $count ->
        [one] + { $count } extra
       *[other] + { $count } extras
    }
get-show-extra-videos =
    { $count ->
        [one] { $count } vídeo
       *[other] { $count } vídeos
    }
get-show-extra-episodes-more = { $episodes } + más
get-show-batch-counting-short = contando…
get-show-plan-also = También en este torrent
get-show-plan-different-show = Otra serie
get-show-plan-whole-torrent = todo el torrent
get-show-plan-videos-unit =
    { $count ->
        [one] vídeo
       *[other] vídeos
    }
get-show-plan-other-summary = Este torrent es de { $other }, no de { $show }.
get-show-plan-other-fallback = esta serie
get-show-plan-complete-with = Serie completa con { $items }.
get-show-plan-complete-only = Paquete de serie completa.
get-show-plan-includes = Incluye { $items }.
get-show-plan-items = { $items }.
get-show-plan-extra-beyond =
    { $count ->
        [one] { $count } vídeo extra además de estos episodios.
       *[other] { $count } vídeos extra además de estos episodios.
    }
get-show-go-other = Obtener { $title }
get-show-go-other-batch = Obtener lote de { $title }
get-show-go-more-count = { $base } + { $count } más
get-show-go-more = { $base } + más

## TorrentRow

torrent-row-state-downloading = Descargando
torrent-row-state-stalled = Atascado
torrent-row-state-metadata = Obteniendo metadatos
torrent-row-state-queued = En cola
torrent-row-state-stopped = Detenido
torrent-row-state-done = Hecho
torrent-row-state-seeding = Compartiendo
torrent-row-state-checking = Comprobando
torrent-row-state-moving = Moviendo
torrent-row-state-error = Error
torrent-row-state-files-missing = Faltan archivos
torrent-row-state-making-room = Haciendo sitio
torrent-row-state-finding-peers = Buscando pares
torrent-row-state-waiting = Esperando
torrent-row-done-of-size = { $done } de { $size }
torrent-row-speed-down = { $speed }/s bajada
torrent-row-speed-up = { $speed }/s subida
torrent-row-time-left = faltan { $time }
torrent-row-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeders
    }
torrent-row-rolling = escalonada, episodios { $next } a { $through } de { $total }
torrent-row-stop = Detener
torrent-row-seed = Compartir

## SourceRow

source-row-counts = { $count } series
source-row-counts-movies =
    { $movies ->
        [one] { $count } series, { $movies } carpeta de películas
       *[other] { $count } series, { $movies } carpetas de películas
    }
source-row-unavailable = No disponible
    .tip = Anibeam no puede acceder a esta carpeta. Si está en un disco que no está conectado o montado, conéctalo y Anibeam la recuperará. Si se movió, quítala aquí y añade la nueva ubicación.
source-row-rescan = Releer
source-row-remove-question = ¿Quitar { $name }, { $count } series y su historial?

## StartSourceSheet

start-source-title = ¿Iniciar { $service } para { $name }?
start-source-busy = Iniciando { $service }. { $name } se activa cuando responda; puede tardar hasta un minuto.
start-source-body = { $service } es el servicio que busca en { $name } para Anibeam. Iniciarlo lo ejecuta en segundo plano en este ordenador, y sigue en marcha después de cerrar Anibeam.
start-source-starting = Iniciando

## SearchProgress

search-progress-why-slow = { $endpoint } tarda en responder ahora mismo.
search-progress-searching = Buscando
search-progress-seconds = { $seconds } s
search-progress-try = Probar { $endpoint }

## ReleaseTable

release-table-col-release = Lanzamiento
release-table-col-group = Grupo
release-table-col-res = Res
release-table-col-rip = Rip
release-table-col-ep = Ep
release-table-col-size = Tamaño
release-table-col-seeders = Seeders
release-table-col-leechers = Leechers
release-table-col-downloads = Descargas
release-table-col-released = Publicado
release-table-tick-all = Seleccionar todos los lanzamientos
release-table-untick-all = Deseleccionar todos los lanzamientos
release-table-on-disk = En el disco
release-table-other-on-disk = Otro lanzamiento en el disco
release-table-season-batch = Lote de la temporada { $season }
release-table-batch = Lote
release-table-via = vía { $source }
release-table-season-episode = T{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = d 'de' MMMM 'de' yyyy, HH:mm
release-table-download = Descargar
release-table-more = y { $count } más. Acota la lista u ordénala para ver otros primero.
release-table-pick = Elegir este lanzamiento

## DownloadsPage

downloads-title = Descargas
downloads-builtin-client = Cliente integrado
downloads-start-done = { $name } está en marcha y activado
downloads-disk-film = Película
downloads-disk-watched = { $size } vistos
downloads-disk-all-watched = todo visto
downloads-delete-watched-menu =
    { $count ->
        [one] Todos los episodios vistos: { $count } episodio, { $size }
       *[other] Todos los episodios vistos: { $count } episodios, { $size }
    }
downloads-delete-finished-menu =
    { $count ->
        [one] Todas las series terminadas que viste: { $count } serie, { $size }
       *[other] Todas las series terminadas que viste: { $count } series, { $size }
    }
downloads-titles-and = { $list } y { $last }
downloads-titles-more = { $list } y { $count } más
downloads-delete-finished-none = Ninguna serie terminada se ha visto entera
downloads-delete-watched-none = No hay nada visto en el disco
downloads-delete-finished-heading =
    { $count ->
        [one] ¿Eliminar { $count } serie terminada, { $size }?
       *[other] ¿Eliminar { $count } series terminadas, { $size }?
    }
downloads-delete-finished-base = { $titles }. Solo incluye series marcadas como terminadas y con todos los episodios vistos; las que siguen en emisión o sin confirmar se conservan. Todos sus archivos (extras incluidos) se moverán a la papelera, y sus torrents se quitarán de { $client } para que se puedan volver a descargar.
downloads-delete-watched-heading =
    { $count ->
        [one] ¿Eliminar { $count } episodio visto, { $size }?
       *[other] ¿Eliminar { $count } episodios vistos, { $size }?
    }
downloads-delete-watched-base = Todos los episodios que has visto, de todas las series. Los episodios sin ver y los extras se conservan. Los archivos y subtítulos se moverán a la papelera para que puedas recuperarlos. Sus torrents se quitarán de { $client } para que se puedan volver a descargar.
downloads-move-to-trash = Mover a la papelera
downloads-remove-group-torrents =
    { $count ->
        [one] Quitar el torrent
       *[other] Quitar sus { $count } torrents
    }
downloads-run-span = { $from } a { $to }
downloads-run-pair = { $first } y { $second }
downloads-gap-missing =
    { $count ->
        [one] Falta el episodio { $runs }
       *[other] Faltan los episodios { $runs }
    }
downloads-gap-not-downloaded =
    { $count ->
        [one] Episodio { $runs } sin descargar
       *[other] Episodios { $runs } sin descargar
    }
downloads-gap-then-not-downloaded = { $runs } sin descargar
downloads-trying-query = Probando { $query }
downloads-client-settings = Ajustes del cliente de torrents
downloads-error-unknown = Algo falló. Inténtalo de nuevo.
downloads-search-all-off = Todas las fuentes están desactivadas. Activa una para buscar.
downloads-turn-on = Activar { $name }
downloads-search-no-sources = Aún no hay fuentes de búsqueda. Añade una lista de fuentes en Ajustes > Descargas.
downloads-no-sources = Aún no hay fuentes donde buscar
downloads-search-none-started = Ninguna fuente pudo iniciar la búsqueda. Inténtalo de nuevo en un momento.
downloads-auto-resolution = Acotado a { $resolution }, la más alta disponible
downloads-search-one-failed = La búsqueda en { $name } no funcionó. Inténtalo de nuevo, o busca en otra fuente.
downloads-search-all-failed = Ninguna fuente pudo buscar. Inténtalo de nuevo en un momento.
downloads-narrowing-on = Acotando por { $name }
downloads-refine-zero = Eso no dejaría nada, así que la lista se queda como está.
downloads-refine-no-match = Ningún lanzamiento coincide con ese término.
downloads-refine-empty = Escribe un término para acotar.
downloads-refine-no-change = Eso no cambiaría nada.
downloads-movie-tick-one = Selecciona un lanzamiento y haz clic en Descargar como película.
downloads-group-downloading = Descargando
downloads-group-seeding = Compartiendo
downloads-group-done = Hecho
downloads-group-stopped = Detenidos
downloads-group-broken = Faltan archivos
downloads-sub-nofeed = No se puede seguir
downloads-sub-complete = Completas
downloads-sub-airing = En emisión
downloads-sub-incomplete = Incompletas
downloads-sub-missing = No están en la biblioteca
downloads-torrents =
    { $count ->
        [one] { $count } torrent
       *[other] { $count } torrents
    }
downloads-rule-film-on-disk = Película, en el disco
downloads-rule-all-here = Los { $total } aquí
downloads-rule-next =
    { $predicted ->
        [yes] Ep { $episode } previsto en { $time }
       *[no] Ep { $episode } en { $time }
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] Ep { $episode } a { $through } previstos en { $time }
       *[no] Ep { $episode } a { $through } en { $time }
    }
downloads-rule-have-of = { $have } de { $total } aquí
downloads-rule-have =
    { $count ->
        [one] { $count } episodio aquí
       *[other] { $count } episodios aquí
    }
downloads-tag-not-downloaded = Sin descargar
downloads-tag-missing = Faltan { $count }
downloads-tag-n-not-downloaded = { $count } sin descargar
downloads-tag-unknown = Desconocido
downloads-speed-down = { $speed }/s bajada
downloads-time-left = faltan { $time }
downloads-repair-trying = Probando búsquedas más cortas
downloads-sent-to-client = { $title } enviado a { $client }
downloads-sent-to-client-adding = { $title } enviado a { $client }. Todavía se está añadiendo.
downloads-files-torrents = lo que descargaron los torrents
downloads-files-torrents-remote = lo que descargaron los torrents, eliminado por { $client }
downloads-files-folder-and = { $folder } y { $torrents }
downloads-unsubscribe-heading = ¿Cancelar la suscripción a { $title }?
downloads-followed-times = Seguida { $count } veces
downloads-keep-one = Conservar una
downloads-keep-heading = Conservar una suscripción para { $title }
downloads-keep-confirm =
    { $count ->
        [one] Quitar la otra
       *[other] Quitar las otras { $count }
    }
downloads-unsubscribe-base = Su feed y su regla de descarga se quitarán de { $client }, así que no se descargarán episodios nuevos.
downloads-unsubscribe-complete-heading = ¿Cancelar la suscripción a las { $count } series completas?
downloads-unsubscribe-complete-base = Sus feeds y reglas de descarga se quitarán de { $client }. Todos sus episodios ya están en tu biblioteca.
downloads-files-folders-and-torrents = sus carpetas y lo que descargaron sus torrents
downloads-subscription-stays = { $base } La suscripción se queda.
downloads-cancel-heading = ¿Cancelar { $title }?
downloads-cancel-group-base =
    { $count ->
        [one] Su descarga se detendrá y se quitará de { $client }.
       *[other] Sus { $count } descargas se detendrán y se quitarán de { $client }.
    }
downloads-files-so-far-it = lo que ha descargado hasta ahora
downloads-files-so-far-they = lo que han descargado hasta ahora
downloads-cancel-download = Cancelar la descarga
downloads-keep-downloading = Seguir descargando
downloads-remove-heading = ¿Quitar { $title }?
downloads-remove-group-base =
    { $count ->
        [one] Su torrent se quitará de { $client }; los archivos se quedan salvo que marques la casilla de abajo.
       *[other] Sus { $count } torrents se quitarán de { $client }; los archivos se quedan salvo que marques la casilla de abajo.
    }
downloads-remove-detail-base =
    { $count ->
        [one] Su { $count } torrent se quitará de { $client }; los archivos se quedan salvo que marques la casilla de abajo.
       *[other] Sus { $count } torrents se quitarán de { $client }; los archivos se quedan salvo que marques la casilla de abajo.
    }
downloads-remove-broken-heading = ¿Quitar los torrents de las { $count } series a las que les faltan archivos?
downloads-remove-broken-base = Sus { $count } torrents se quitarán de { $client }. Sus carpetas no existen, así que no se tocará ningún archivo; las suscripciones se quedan.
downloads-remove-torrent-heading = ¿Quitar este torrent?
downloads-files-it-downloaded = lo que descargó
downloads-cancel-torrent-heading = ¿Cancelar esta descarga?
downloads-cancel-many-heading =
    { $count ->
        [one] ¿Cancelar { $count } descarga?
       *[other] ¿Cancelar { $count } descargas?
    }
downloads-cancel-many-base = Todas las descargas de esta serie se detendrán y se quitarán de { $client }.
downloads-cancel-many-finished = { $base } Las terminadas ({ $count }) también se quitarán de { $client }, y sus archivos se quedan.
downloads-cancel-all = Cancelarlas todas
downloads-summary-connecting = Conectando.
downloads-summary-client-on = { $client } { $version } está conectado.
downloads-summary-client-off = { $client } no está conectado. Revisa su dirección y contraseña en Ajustes > Descargas.
downloads-summary-native = Anibeam busca en tus fuentes por sí mismo.
downloads-summary-native-with = Anibeam busca en tus fuentes por sí mismo. { $client }
downloads-subscribed-as = Suscrito como { $name }.
downloads-asked-to-subscribe = Se pidió a { $client } que se suscriba a { $name }. Todavía se está configurando.
downloads-repaired =
    { $count ->
        [one] { $name } reparado: el feed encuentra { $count } lanzamiento
       *[other] { $name } reparado: el feed encuentra { $count } lanzamientos
    }
downloads-repaired-keeps =
    { $count ->
        [one] { $name } reparado: el feed encuentra { $count } lanzamiento y la regla conserva “{ $term }”
       *[other] { $name } reparado: el feed encuentra { $count } lanzamientos y la regla conserva “{ $term }”
    }
downloads-sent-torrents =
    { $count ->
        [one] { $count } torrent enviado a { $client }.
       *[other] { $count } torrents enviados a { $client }.
    }
downloads-sent-torrents-adding =
    { $count ->
        [one] { $count } torrent enviado a { $client }. Todavía se está añadiendo.
       *[other] { $count } torrents enviados a { $client }. Todavía se están añadiendo.
    }
downloads-added-torrents =
    { $count ->
        [one] { $count } torrent añadido.
       *[other] { $count } torrents añadidos.
    }
downloads-trashed-paths =
    { $count ->
        [one] { $count } ruta de { $title } movida a la papelera
       *[other] { $count } rutas de { $title } movidas a la papelera
    }
downloads-show-gone = Esa serie ya no está en la biblioteca
downloads-activity-hide = Ocultar actividad
downloads-activity = Actividad
downloads-moving =
    { $count ->
        [one] { $count } descarga activa
       *[other] { $count } descargas activas
    }
downloads-back = Volver a Descargas
downloads-chip-search-ready = Búsqueda lista
downloads-chip-search-starting = Iniciando búsqueda
downloads-chip-search-off = Búsqueda desactivada
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } desactivado
downloads-chip-client-not-connected = { $client } no está conectado. Reconecta, o revisa su dirección en Ajustes
downloads-chip-client-switch = Haz clic para cambiar de cliente
downloads-connecting = Conectando
downloads-reconnect = Reconectar
downloads-search-placeholder = Busca una serie o el nombre de un lanzamiento
downloads-search-go-tip = Buscar nombres de lanzamientos en { $names }
downloads-search-go-off = Todas las fuentes están desactivadas.
downloads-suggest-airing =
    { $predicted ->
        [yes] En emisión, episodio { $episode } previsto en { $time }
       *[no] En emisión, episodio { $episode } en { $time }
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] En emisión, episodios { $episode } a { $through } previstos en { $time }
       *[no] En emisión, episodios { $episode } a { $through } en { $time }
    }
downloads-suggest-finished = Finalizada
downloads-suggest-in-library = En tu biblioteca
downloads-suggest-on-anilist = En AniList, no en tu biblioteca
downloads-plan-to-watch = Quiero verlo
downloads-suggest-release-search = Buscar en su lugar nombres de lanzamientos con “{ $query }” en { $names }
downloads-key-return = Intro
downloads-magnet-invalid = Este enlace magnet no indica ningún torrent
downloads-magnet-film = Descargar como película
downloads-sources = Fuentes
downloads-source-hint-starting = iniciando
downloads-source-hint-down = detenida
downloads-source-with-state = { $name }: { $state }
downloads-source-tip-down = { $name } necesita un servicio auxiliar que no está en marcha. Haz clic para iniciarlo.
downloads-source-tip-on = Las búsquedas preguntan a { $name }. Haz clic para desactivarla.
downloads-source-tip-off = Desactivada. Haz clic para volver a preguntar a { $name }.
downloads-source-tip-url = { $tip } { $url }
downloads-check = Comprobar
    .tip = Pregunta si cada fuente bajo demanda está en marcha. No inicia nada.
downloads-check-busy = Comprobando
downloads-back-to-grid = Volver a la cuadrícula
    .tip = Vuelve a { $title } y a lo que encontró cada proveedor. Escape hace lo mismo.
downloads-releases-on =
    { $count ->
        [one] { $count } lanzamiento en { $name }
       *[other] { $count } lanzamientos en { $name }
    }
downloads-found-searching = buscando
downloads-found-failed = falló
downloads-found-cancelled = cancelada
downloads-found-retry-tip =
    { $why }
    Haz clic para reintentar
downloads-facet-groups = Grupo
downloads-facet-quality = Calidad
downloads-facet-words = Palabras
downloads-filters-fewer = Menos filtros
downloads-filters-more = Más filtros ({ $count })
downloads-narrow-placeholder = Acota con un término, o -término para descartar
downloads-best-match = Mejor coincidencia
    .tip = Conserva los lanzamientos que se parecen al mejor: { $query }
downloads-best-match-none = Ningún lanzamiento destaca aquí
downloads-strip-have-of = { $have } de { $total } episodios en el disco
downloads-strip-have =
    { $count ->
        [one] { $count } episodio en el disco
       *[other] { $count } episodios en el disco
    }
downloads-strip-next =
    { $predicted ->
        [yes] episodio { $episode } previsto en { $time }
       *[no] episodio { $episode } en { $time }
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] episodios { $episode } a { $through } previstos en { $time }
       *[no] episodios { $episode } a { $through } en { $time }
    }
downloads-strip-complete = completa
downloads-strip-line-more = { $disk }, { $more }.
downloads-sentence = { $text }.
downloads-strip-none-on-disk = Ninguno de estos lanzamientos es de un episodio que ya tengas.
downloads-strip-on-disk =
    { $count ->
        [one] { $count } lanzamiento de aquí es el archivo que tienes, marcado En el disco
       *[other] { $count } lanzamientos de aquí son el archivo que tienes, marcados En el disco
    }
downloads-strip-other-on-disk =
    { $count ->
        [one] { $count } lanzamiento es de un episodio que tienes de otro lanzamiento
       *[other] { $count } lanzamientos son de un episodio que tienes de otro lanzamiento
    }
downloads-strip-both = { $first }; { $second }.
downloads-tick-missing =
    { $count ->
        [one] Seleccionar { $count } episodio que falta
       *[other] Seleccionar los { $count } episodios que faltan
    }
    .tip = Para cada episodio que falta, selecciona el lanzamiento con más seeders
downloads-open-in-library = Abrir en la biblioteca
downloads-not-this-show = No es esta serie
downloads-no-releases = Sin lanzamientos
downloads-try-source = Probar { $name }
downloads-ticked =
    { $count ->
        [one] { $count } lanzamiento seleccionado
       *[other] { $count } lanzamientos seleccionados
    }
downloads-nothing-ticked = No hay nada seleccionado
downloads-ticked-size = { $size } en total.
downloads-tick-all = Seleccionar todos
downloads-working = Trabajando
downloads-download-ticked =
    { $count ->
        [one] Descargar { $count } lanzamiento
       *[other] Descargar { $count } lanzamientos
    }
downloads-download-shown = Descargar los { $count } visibles
downloads-download-all = Descargar los { $count }
downloads-download-movie = Descargar como película
    .tip = Un lanzamiento seleccionado, guardado directamente en la carpeta de películas
downloads-subscribe = Suscribirse
downloads-name-placeholder = Tomado del primer lanzamiento
downloads-subscribe-search = Suscribirse a esta búsqueda
downloads-subscribe-no-feed = Aquí no hay feed al que suscribirse
downloads-preview-again = Volver a mostrar la regla
downloads-preview-show = Mostrar la regla que crea
downloads-preview-from = De { $host }
downloads-preview-from-named = De { $host } ({ $name })
downloads-preview-must = Debe contener { $terms }
downloads-preview-must-not = No debe contener { $terms }
downloads-lens-gaps-count = Huecos en tu biblioteca  { $count }
downloads-lens-airing-count = En emisión  { $count }
downloads-lens-following-count = Siguiendo  { $count }
downloads-lens-downloaded-count = Descargado  { $count }
downloads-nothing-missing = No falta nada
downloads-need-files =
    { $count ->
        [one] A { $count } descarga le faltan archivos
       *[other] A { $count } descargas les faltan archivos
    }
downloads-need-errors =
    { $count ->
        [one] { $count } descarga se detuvo por un error
       *[other] { $count } descargas se detuvieron por un error
    }
downloads-need-show = Mostrar
downloads-lens-airing-none = Nada de tu biblioteca está en emisión
downloads-airing-now = En emisión
downloads-lens-following = Siguiendo
downloads-card-next =
    { $predicted ->
        [yes] Episodio { $episode } previsto en { $time }
       *[no] Episodio { $episode } en { $time }
    }
downloads-card-next-span =
    { $predicted ->
        [yes] Episodios { $episode } a { $through } previstos en { $time }
       *[no] Episodios { $episode } a { $through } en { $time }
    }
downloads-rules-error = Anibeam no pudo leer tus suscripciones. Inténtalo de nuevo en un momento.
downloads-removing-to-go = Quitando, faltan { $count }
downloads-unsubscribe-all = Cancelar las { $count }
downloads-unsubscribe = Cancelar suscripción
downloads-no-rules = Sin suscripciones
downloads-search = Buscar
downloads-usage-watched = Visto
downloads-usage-not-watched = Sin ver
downloads-deleting = Eliminando
downloads-delete-watched = Eliminar lo visto
downloads-delete-watched-frees = Eliminar { $size } vistos
downloads-remove-all = Quitar los { $count }
downloads-on-disk = En el disco
downloads-nothing-downloaded = Nada descargado
downloads-client-off-title = { $client } no está conectado
downloads-connect-again = Reconectar
downloads-view-grid = Cuadrícula
downloads-view-list = Lista
downloads-chip-subscribed = Suscrito
downloads-speed-up = { $speed }/s subida
downloads-broken-some = { $count } con archivos que faltan
downloads-tag-watched = Visto

## PlayerDelays.qml

player-delays-title = Retardo
player-delays-subtitles = Subtítulos
player-delays-audio = Audio
player-delays-subtitles-earlier = Subtítulos 0,1 s antes
player-delays-subtitles-later = Subtítulos 0,1 s después
player-delays-audio-earlier = Audio 0,1 s antes
player-delays-audio-later = Audio 0,1 s después
player-delays-reset = Volver a 0 hasta el próximo archivo
player-delays-none = Sin retardo

## TrackPicker.qml

track-picker-off = Ninguno

## RollControls.qml

roll-controls-window = Manteniendo { $ahead } listos: episodios { $next } a { $through } de { $total }
roll-controls-window-watched = Manteniendo { $ahead } listos: episodios { $next } a { $through } de { $total }, { $watched } vistos
roll-controls-more = Obtener { $count } más
roll-controls-more-tip = Descarga ahora los siguientes episodios. Las descargas escalonadas se reanudan cuando te pongas al día.
roll-controls-fewer-tip = Mantener uno menos por delante
roll-controls-ahead = { $count } por delante
roll-controls-further-tip = Mantener uno más por delante
roll-controls-all = Obtener todos
roll-controls-all-tip = Dejar de mantener unos pocos listos y descargar todos los episodios que quedan
roll-controls-all-question = ¿Descargar los { $count } episodios que quedan?

## PlayerChrome.qml

player-chrome-delays = Retardo de subtítulos y audio
player-chrome-audio = Pista de audio
player-chrome-subtitles = Subtítulos
player-chrome-subtitles-off = Subtítulos desactivados
player-chrome-casting-to = Enviando a { $device }
player-chrome-cast = Enviar a una tele
player-chrome-mark-watched = Marcar como visto
player-chrome-shortcuts = Atajos de teclado
player-chrome-fullscreen = Pantalla completa
player-chrome-exit-fullscreen = Salir de pantalla completa
player-chrome-stay = Quedarse
player-chrome-skip-intro = Saltar intro
player-chrome-skip-outro = Saltar outro
player-chrome-playing-on = Reproduciendo en { $device }
player-chrome-replay = Repetir

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = Retroceder 10 segundos
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = Avanzar 10 segundos
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = Reproducir aquí

## PlayerPage.qml

player-title = Reproductor
player-next = Siguiente
player-next-season = Siguiente temporada
player-extra-no-next = Un extra no tiene episodio siguiente
player-last-episode = Este es el último episodio
player-extra-no-previous = Un extra no tiene episodio anterior
player-first-episode = Este es el primer episodio
player-resumed-at = Reanudado en { $time }
player-start-over = Empezar de nuevo
player-audio-track = Audio: { $track }
player-subtitles-track = Subtítulos: { $track }
player-subtitles-on = Subtítulos: activados
player-subtitles-off = Subtítulos desactivados
player-no-subtitles = Este archivo no tiene subtítulos
player-delay-seconds = { $value } s
player-audio-delay = Retardo de audio { $value }
player-subtitle-delay = Retardo de subtítulos { $value }
player-volume = Volumen { $volume }
player-speed = Velocidad { $speed }×
player-hold-fast = 2× mientras lo mantienes
player-no-chapters = Este archivo no tiene capítulos
player-last-chapter = Este es el último capítulo
player-chapter = Capítulo { $number }
player-chapter-titled = Capítulo { $number }: { $title }
player-screenshot-saved = Guardada en Imágenes/Anibeam
player-skipped-intro = Intro saltada
player-skipped-outro = Outro saltado
player-undo = Deshacer
player-not-tracked-because = Sin registrar: { $reason }.
player-outcome-said = { $tracker }: { $words }
player-outcome-failed = No se pudo actualizar { $tracker }
player-outcome-ok = { $tracker } ok
player-outcome-at = { $tracker } en { $progress }
player-outcome-tracked = Registrado
player-outcome-not-tracked = Sin registrar
player-outcome-could-not-update = No se pudo actualizar tu lista
player-outcome-tracked-list = Registrado: { $list }
player-outcome-not-tracked-list = Sin registrar: { $list }
player-outcome-failed-list = No se pudo actualizar tu lista: { $list }
player-rated = Nota { $score }
player-score-failed = No se pudo guardar la nota
player-would-not-play = Este episodio no se pudo reproducir. El archivo puede estar dañado o ya no estar.
player-get-it-again = Obtenerlo de nuevo
player-frame = Fotograma { $number } en { $time }
player-audio-title = Audio
player-subtitles-title = Subtítulos
player-cast-to = Enviar a
player-cast-looking = Buscando Chromecasts y teles
player-cast-unreachable = No se pudo llegar a la tele
player-cast-tv = TV
player-cast-stop = Dejar de enviar a { $device }
player-cast-connecting = Conectando
player-cast-loading = Cargando
player-cast-playing = Reproduciendo
player-cast-paused = En pausa
player-cast-finished = Terminado
player-cast-stopped = Detenido
player-cast-device = { $device }, { $kind }
player-rate-prompt = Último episodio registrado. ¿Puntúas esta serie?
player-rate = Puntuar
player-not-now = Ahora no
player-rewatching = ¿Repitiendo la serie?

## EndpointReposPanel.qml

endpoint-repos-panel-title = Listas de fuentes
endpoint-repos-panel-could-not-start = Anibeam no pudo iniciar eso. Inténtalo de nuevo en un momento.
endpoint-repos-panel-needs-value = { $name } necesita un valor
endpoint-repos-panel-values-of = Valores de { $name }
endpoint-repos-panel-asks-again = { $name } versión { $version } vuelve a pedirlo
endpoint-repos-panel-needs-fields = Necesita { $fields } antes de buscar.
endpoint-repos-panel-no-longer-offered = Su lista de fuentes ya no la ofrece.
endpoint-repos-panel-update-requests-to = La actualización envía peticiones a { $host }.
endpoint-repos-panel-unreadable = No se pudo leer esta lista de fuentes. Haz clic en Actualizar listas para volver a intentarlo.
endpoint-repos-panel-checking = Comprobando
endpoint-repos-panel-add = Añadir
endpoint-repos-panel-fingerprint = Huella de la clave  { $fingerprint }
endpoint-repos-panel-saving = Guardando
endpoint-repos-panel-install = Instalar
endpoint-repos-panel-update = Actualizar
endpoint-repos-panel-added-by-you = añadida por ti
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = Actualizar a v{ $version }
endpoint-repos-panel-add-value = Añadir su valor
endpoint-repos-panel-change = Cambiar { $fields }
endpoint-repos-panel-asks-for = Pide { $fields }.
endpoint-repos-panel-by-hand = Añadir una a mano
endpoint-repos-panel-name = Nombre
endpoint-repos-panel-refreshing = Actualizando
endpoint-repos-panel-refresh = Actualizar listas
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = ¿Añadir esta lista de fuentes desde el enlace?
endpoint-repos-panel-link-no-url = Este enlace no incluye la dirección de una lista de fuentes.
endpoint-repos-panel-link-not-a-url = No se pudo leer la dirección de la lista de fuentes de este enlace.
endpoint-repos-panel-link-not-https = La dirección de la lista de fuentes de este enlace no usa https, así que no se añadió nada.
endpoint-repos-panel-adult-name = { $name } (18+)

## SourceAttach.qml

source-attach-placeholder = Pega la dirección de una lista de fuentes
source-attach-what = ¿Qué es una lista de fuentes?
source-attach-recent = Usadas antes
source-attach-added = { $count ->
    [one] Se añadió { $name }: { $count } fuente activada.
   *[other] Se añadió { $name }: { $count } fuentes activadas.
}
source-attach-added-none = Se añadió { $name }. No hay ninguna fuente nueva que activar.
source-attach-waiting = { $count ->
    [one] { $names } necesita un valor primero.
   *[other] { $names } necesitan un valor primero.
}
source-attach-fill-in = Completar

## ScheduleSheet.qml

schedule-episodes-range = Episodios { $first } a { $last }
schedule-day-format = ddd d MMM yyyy
schedule-month-format = MMMM 'de' yyyy
schedule-tile-day-format = d MMM
schedule-tile-month-format = MMM yyyy
schedule-some-time-in = En algún momento de { $year }
schedule-no-date-yet = Aún sin fecha
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = Sin fecha
schedule-tile-last = Último
schedule-tile-out = Salió
schedule-ends-at = Termina en el episodio { $number }
schedule-dated-by-site = { $count } con fecha de { $site }
schedule-dated-by-record = { $count } de los metadatos
schedule-set-by-you = { $count } fijadas por ti
schedule-guessed-weekly = { $count } estimadas semanalmente
schedule-nothing-set = Aún no hay nada fijado
schedule-saved = Guardado
schedule-cleared = Notas de horario borradas
schedule-title = Episodios y fechas
schedule-season = Temporada { $number }
schedule-ask-agent = Preguntar a { $agent }
schedule-done-pasting = Listo
schedule-paste-list = Pegar una lista
schedule-agent-looking = { $agent } está buscando las fechas. No se guarda nada hasta que pulses Guardar.
schedule-agent-stopped = { $agent } se detuvo: { $error }
schedule-stop = Detener
schedule-paste-placeholder = Pega una lista de lanzamientos, una tabla o una publicación
schedule-show-more = Mostrar más episodios
schedule-picked-one = Episodio { $number }:
schedule-picked = { $count ->
    [one] { $count } episodio:
   *[other] { $count } episodios:
}
schedule-date-placeholder = 7 enero, marzo 2027, 2027
schedule-set-date = Fijar fecha
schedule-weekly = Semanal
schedule-not-last = No es el último
schedule-last-episode = Último episodio
schedule-clear-date = Borrar fecha

## ShowPage.qml

show-title = Serie
show-runtime-each = { $runtime } cada uno
show-add-to-list = Añadir a lista
show-moving-to = Pasando a { $list }
show-moved-to = Pasada a { $list }
show-relation-related = Relacionada
show-relation-format = { $relation }, { $format }
show-no-poster = Sin cartel
show-reading-anilist = Leyendo AniList
show-not-in-library = No está en tu biblioteca
show-get-episodes = Obtener episodios
show-trailer = Tráiler
show-forecast = { $percent } % para ti
show-because-you-watched = Porque viste
show-hidden-loved = { $count ->
    [one] Coincide con una etiqueta oculta que te suele gustar
   *[other] Coincide con { $count } etiquetas ocultas que te suelen gustar
}
show-you-gave-it = Le diste { $score }
show-story = Historia
show-related = Relacionadas
show-recommendations = Recomendaciones
show-from-anilist = De AniList
show-reading-rest = Leyendo el resto de AniList

## ConnectSheet.qml

connect-connected-to = Conectado a { $name }
connect-connect-to = Conectar { $name }
connect-did-not-finish = El inicio de sesión no terminó
connect-finish-in-browser = Termina en tu navegador
connect-signed-in-anilist = Sesión iniciada como { $account }. Tu lista está en la página Viendo.
connect-signed-in-mal = Sesión iniciada como { $account }. Los episodios se marcan allí mientras ves.
connect-page-open = La página de inicio de sesión de { $name } está abierta en tu navegador. Aprueba Anibeam allí y este diálogo se cerrará solo.
connect-page-opening = Abriendo la página de inicio de sesión de { $name } en tu navegador.
connect-open-watching = Abrir Viendo
connect-done = Hecho
connect-open-again = Volver a abrir la página de inicio de sesión
connect-client-secret = Secreto de cliente
connect-save-try-again = Guardar y reintentar
connect-change-client-id = Cambiar el Client ID
connect-step-create-anilist = Crea el cliente en AniList
connect-step-create-mal = Crea la app en MyAnimeList
connect-step-create-anilist-body = Abre los ajustes de desarrollador de AniList, crea un cliente nuevo y pega esta dirección en su campo Redirect URL tal cual está aquí.
connect-step-create-mal-body = Abre la página de API de MyAnimeList, crea un ID con App Type "other" y pega esta dirección en su campo App Redirect URL tal cual está aquí.
connect-open-developer-page = Abrir la página de desarrollador
connect-copy-address = Copiar la dirección
connect-step-paste-id = Pega el ID de la app
connect-step-paste-id-anilist = AniList lo llama Client ID: el número de la página de tu nuevo cliente.
connect-step-paste-id-mal = MyAnimeList lo llama Client ID: la cadena larga de la página de tu nueva app.
connect-client-id = Client ID
connect-client-secret-web = Secreto de cliente (solo para apps web)
connect-step-connect-body = Se abrirá tu navegador para que inicies sesión en { $name } y apruebes Anibeam.

## SettingsPage

settings-title = Ajustes
settings-search-placeholder = Buscar ajustes
settings-needs-attention = Requiere atención
settings-section-library = Biblioteca
settings-section-player = Reproductor
settings-section-accounts = Cuentas
settings-section-appearance = Apariencia
settings-section-playback = Reproducción
settings-section-keys = Teclado
settings-section-downloads = Descargas
settings-section-tracking = Seguimiento
settings-section-connections = Conexiones
settings-section-plugins = Complementos
settings-section-browse = Explorar
settings-section-storage = Datos y almacenamiento
settings-section-security = Seguridad y privacidad
settings-section-advanced = Avanzado
settings-section-about = Acerca de
settings-section-supporters = Colaboradores
settings-section-developer = Desarrollador
settings-results =
    { $count ->
        [one] { $count } ajuste coincide
       *[other] { $count } ajustes coinciden
    }
settings-results-none = Nada coincide

settings-find-folders =
    .words = añadir carpeta revisar releer escanear quitar fuente ruta colección
settings-find-matching =
    .words = metadatos info serie proveedor anilist tvmaze orden reconocer
settings-find-hidden-shows =
    .words = ocultas ocultar mostrar
settings-find-hidden-airing =
    .words = no interesa emisión mostrar otra vez
settings-find-calendar =
    .words = calendario ics ical emisión horario suscribir
settings-find-anime-lists =
    .words = anilist myanimelist mal iniciar sesión conectar cuenta desconectar tracker
settings-find-main-list =
    .words = progreso tarjetas principal tracker
settings-find-sync-now =
    .words = actualizar sincronizar progreso listas tracker
settings-find-on-hold =
    .words = en espera pausa inactivas sin tocar días
settings-find-language =
    .words = idioma traducción configuración regional español inglés
settings-find-title-language =
    .words = título romaji inglés japonés nombre
settings-find-mode =
    .words = oscuro claro sistema tema noche
settings-find-theme =
    .words = color colores terminal escritorio sistema tema origen kitty esquema base16 acento resaltado
settings-find-text-size =
    .words = fuente letra palabras más grande más pequeño zoom escala leer accesibilidad
settings-find-density =
    .words = compacto cómodo espaciado tamaño densidad
settings-find-poster-size =
    .words = tarjetas carteles pequeño mediano grande
settings-find-grid-display =
    .words = compacta cómoda cuadrícula tarjetas carteles títulos debajo vista diseño
settings-find-out-now =
    .words = emisión disponibles tarjetas lista filas estilo banner carteles
settings-find-out-now-cards =
    .words = emisión disponibles cuadrícula columnas filas diseño
settings-find-reduce-motion =
    .words = animación movimiento accesibilidad
settings-find-app-icon =
    .words = icono logo lanzador dock barra de tareas ventana oscuro
settings-find-skip-intros =
    .words = opening op intro saltar automático aniskip capítulos
settings-find-skip-outros =
    .words = ending ed créditos outro saltar automático aniskip
settings-find-mpv-settings =
    .words = mpv mpv.conf configuración avanzado
settings-find-discord =
    .words = discord rich presence estado perfil
settings-find-next-episode =
    .words = siguiente botón título reproducción automática final
settings-find-subtitle-languages =
    .words = idioma pista subtítulos
settings-find-audio-languages =
    .words = idioma pista doblaje japonés audio
settings-find-start-over =
    .words = restablecer predeterminado estilo subtítulos
settings-find-size =
    .words = escala tamaño subtítulos
settings-find-position =
    .words = altura margen posición subtítulos
settings-find-styled =
    .words = ass sobrescribir forzar estilo
settings-find-font =
    .words = fuente tipografía letra
settings-find-text-colour =
    .words = color texto
settings-find-outline =
    .words = borde contorno trazo
settings-find-background =
    .words = fondo caja opacidad
settings-find-bold =
    .words = negrita grosor
settings-find-keys-player =
    .words = teclado atajos teclas
settings-find-keys-player-around =
    .words = teclado atajos pantalla completa siguiente anterior episodio atrás
settings-find-keys-around =
    .words = teclado atajos atrás adelante clic derecho menú pantalla completa
settings-find-keys-anywhere =
    .words = teclado atajos teclas ajustes salir
settings-find-torrent-client =
    .words = qbittorrent contraseña usuario dirección webui seedbox cliente torrent
settings-find-next-few =
    .words = escalonadas escalonar descargas episodios por delante eliminar vistos conservar disco espacio
settings-find-seeding =
    .words = compartir seed seeding subir subida ratio torrent salas
settings-find-unsubscribe =
    .words = cancelar suscripción feeds terminadas limpiar
settings-find-delete-watched =
    .words = eliminar borrar vistos terminados series liberar espacio disco limpiar papelera
settings-find-last-search =
    .words = descargas búsqueda recordar
settings-find-search-sources =
    .words = endpoints feeds configuración fuentes
settings-find-source-lists =
    .words = repo repos endpoint firmado endpoints jackett prowlarr listas fuentes
settings-find-share-tailscale =
    .words = móvil android tailnet tailscale remoto host compartir
settings-find-stream =
    .words = streaming reproducir enviar episodios móvil archivos
settings-find-devices =
    .words = confianza de confianza desactivar bloquear dispositivo tailscale
settings-find-paired =
    .words = emparejar emparejamiento emparejado desemparejar móvil dispositivo quitar código
settings-find-back-up =
    .words = exportar copia respaldo archivo json
settings-find-restore =
    .words = importar restaurar archivo json
settings-find-image-cache =
    .words = carteles borrar imágenes disco caché
settings-find-files =
    .words = base de datos datos configuración caché carpeta ruta
settings-find-help-folders =
    .words = ayuda carpeta estructura nombres episodios temporadas películas archivos
settings-find-help-else =
    .words = ayuda configuración bienvenida guía notificar fallo problema incidencia
settings-find-version =
    .words = versión compilación novedades cambios
settings-find-setup =
    .words = primer inicio guía bienvenida configurar otra vez
settings-find-updates =
    .words = estable nightly canal comprobar actualizaciones
settings-find-developer-options =
    .words = depuración debug tiempos desarrollador
settings-find-ratings =
    .words = imdb créditos valoraciones
settings-find-tmdb =
    .words = tmdb themoviedb créditos películas cine
settings-find-usage =
    .words = registro uso telemetría analítica estadísticas enviar exportar
settings-find-licenses =
    .words = código abierto licencias gpl legal
settings-find-privacy-policy =
    .words = política privacidad legal
settings-find-supporters =
    .words = apoyar donar patreon ko-fi kofi patrocinador discord
settings-find-time-format =
    .words = reloj hora 12h 24h formato am pm
settings-find-date-format =
    .words = fecha calendario aaaa yyyy mm dd formato
settings-find-update-after-watching =
    .words = auto marcar actualizar progreso tracker visto
settings-find-open-menu-on-add =
    .words = seguimiento menú añadir biblioteca preguntar
settings-find-show-airing-time =
    .words = próximo episodio emisión cuenta atrás calendario hora
settings-find-show-recommended =
    .words = recomendadas para ti descubrimiento inicio ocultar mostrar

## SettingsDownloadsTab

settings-downloads-title = Descargas
settings-downloads-torrent-trying = Probando { $client }.
settings-downloads-torrent-answered = Conectado a { $client } { $version }.
settings-downloads-torrent-failed = { $client } no se conectó. Revisa arriba dirección y contraseña y vuelve a probar.
settings-downloads-torrent-untried = Aún sin probar.
settings-downloads-password-saved = Hay una contraseña guardada aquí para este cliente.
settings-downloads-password-anirss = Se usa la contraseña que guardó el ayudante de búsqueda; guarda una aquí para no depender de ella.
settings-downloads-password-none = No hay contraseña guardada. Un cliente que omite el inicio de sesión para este equipo no la necesita.
settings-downloads-torrent-title = Cliente de torrents
settings-downloads-which-client = Qué cliente
settings-downloads-pick-for-me = Auto
settings-downloads-my-own = El mío
settings-downloads-built-in = Integrado
settings-downloads-add-client = Añadir
settings-downloads-name = Nombre
settings-downloads-name-placeholder = Con el nombre de su dirección
settings-downloads-address = Dirección
settings-downloads-username = Usuario
settings-downloads-password = Contraseña
settings-downloads-secret-saved = Guardada
settings-downloads-secret-unset = Sin definir
settings-downloads-save-to = Guardar en
settings-downloads-save-to-client = La carpeta propia de qBittorrent
settings-downloads-save-to-reset = Restablecer
settings-downloads-save-to-pick = Guardar descargas en
settings-downloads-connection = Conexión
settings-downloads-details = Detalles
settings-downloads-details-torrent = Error devuelto por { $client }.
settings-downloads-test-trying = Probando
settings-downloads-test-save = Guardar y probar
settings-downloads-test = Probar
settings-downloads-roll-title = Descargas escalonadas
settings-downloads-roll-big = Activar en series largas
settings-downloads-roll-ahead = Episodios por delante
settings-downloads-unit-episodes = episodios
settings-downloads-roll-over = Escalonar series de más de
settings-downloads-roll-watched = Episodios vistos
settings-downloads-roll-delete = Eliminar episodios vistos
settings-downloads-keep-behind = Episodios vistos que conservar
settings-downloads-seeding-title = Compartir
settings-downloads-seeding-rooms = Salas para ver juntos
settings-downloads-disk-title = Espacio en disco
settings-downloads-watched-on-disk = Episodios vistos en disco
settings-downloads-watched-none = Ninguno
settings-downloads-subscriptions-title = Suscripciones y búsquedas
settings-downloads-last-search = Recordar la última búsqueda
settings-downloads-prune = Cancelar suscripción a series terminadas
settings-downloads-magnet = Enlaces magnet
settings-downloads-magnet-anibeam = Los abre Anibeam
settings-downloads-magnet-other = Los abre otra aplicación
settings-downloads-magnet-none = Nada los abre
settings-downloads-magnet-use = Abrirlos en Anibeam
settings-downloads-unsaved = Cambios sin guardar
settings-downloads-discard = Descartar

## SettingsDeveloperTab

settings-developer-title = Desarrollador
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds } s
settings-developer-switches = Interruptores
settings-developer-load-images = Cargar imágenes
settings-developer-overlay = Capa de carga de página
settings-developer-hitboxes = Superposición de hitboxes (F3, G)
settings-developer-read-cache = Guardar lecturas de la biblioteca
settings-developer-poster-pool = Precargar carteles en segundo plano
settings-developer-options = Opciones de desarrollador
settings-developer-memory = Memoria
settings-developer-memory-unknown = Este sistema no indica cuánta memoria usa la app.
settings-developer-in-use = En uso
settings-developer-peak = Pico
settings-developer-heap = Heap
settings-developer-files-mapped = Archivos mapeados
settings-developer-threads = Hilos
settings-developer-give-back = Liberar memoria
settings-developer-released = { $before } a { $after }
settings-developer-free-now = Liberar ahora
settings-developer-images-total = Imágenes desde el inicio
settings-developer-images-total-line = { $decodes } decodificadas, { $pixels } de píxeles a partir de { $disk } en disco, { $ms } ms
settings-developer-loads = Cargas de página
settings-developer-touring = Midiendo, { $at } de { $steps }
settings-developer-tour = Medir cada página
settings-developer-copy-report = Copiar informe
settings-developer-col-page = Página
settings-developer-col-built = Construida
settings-developer-col-painted = Pintada
settings-developer-col-settled = Asentada
settings-developer-col-calls = Llamadas, datos
settings-developer-col-decodes = Decodificaciones, tiempo, píxeles
settings-developer-col-items = Elementos
settings-developer-col-offscreen = Imágenes fuera de vista
settings-developer-col-memory = Memoria
settings-developer-load-no-images = { $page }, sin imágenes
settings-developer-offscreen-of = { $offscreen } de { $total }
settings-developer-loads-empty = Abre cualquier página y aparecerá aquí.
settings-developer-load-images-off = { $page }, imágenes desactivadas
settings-developer-load-frames = { $frames } fotogramas pintados durante la carga; el mayor hueco entre fotogramas fue { $gap }.
settings-developer-load-frames-timed-out = { $frames } fotogramas pintados durante la carga; el mayor hueco entre fotogramas fue { $gap }. Se agotó la espera de las imágenes tras 15 s.
settings-developer-built = Construida
settings-developer-settled = Asentada
settings-developer-core-data = Datos del núcleo
settings-developer-pixels = Píxeles decodificados
settings-developer-page-items = Elementos de la página
settings-developer-cached-images = Imágenes ya en memoria
settings-developer-calls = Llamadas al núcleo, las más lentas primero
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  en caché
settings-developer-call = { $name }  { $ms } ms  { $size }  núcleo { $core }, a QML { $qml }
settings-developer-decodes = Decodificaciones más lentas
settings-developer-decodes-line = { $count } decodificaciones seguidas en el hilo de imágenes, { $span } de la primera a la última; { $requests } pedidas, { $cached } ya decodificadas, { $blocked } bloqueadas
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } a { $w }x{ $h }  { $size }
settings-developer-decodes-none = Nada decodificado: todas las imágenes ya estaban en memoria.
settings-developer-images-were-off = Las imágenes estaban desactivadas.
settings-developer-scene = De qué está hecha la página
settings-developer-scene-line = { $items } elementos, { $offscreen } fuera de la ventana; { $texts } textos, { $shapes } formas, { $icons } iconos; { $images } imágenes, { $imagesOffscreen } de ellas fuera de la ventana con { $size }
settings-developer-copy-load = Copiar esta carga
settings-developer-tour-title = Cada página, con y sin imágenes
settings-developer-col-built-on = Construida, con imágenes
settings-developer-col-built-off = Construida, sin imágenes
settings-developer-col-settled-on = Asentada, con
settings-developer-col-settled-off = Asentada, sin
settings-developer-col-decodes-time = Decodificaciones, tiempo
settings-developer-col-data = Datos
settings-developer-tour-peak = Pico de memoria durante la medición { $size }
settings-developer-events = Eventos
settings-developer-event-rate = { $kind } { $count }/min, { $size }
settings-developer-events-filter = Filtrar por palabras, tipo o etapa
settings-developer-event-plain = { $message }   (simple: { $plain })
settings-developer-copy-events = Copiar eventos

## SettingsKeysTab

settings-keys-title = Teclado
settings-keys-player = En el reproductor
settings-keys-player-around = Moverse por el reproductor
settings-keys-around = Moverse por la app
settings-keys-anywhere = En cualquier sitio

## KeyHelp

key-help-title = Atajos de teclado
key-help-group-playback = Reproducción
key-help-group-navigation = Navegación
key-help-group-library = Biblioteca
key-help-key-space = Espacio / K
key-help-key-left-right = Izquierda / Derecha
key-help-key-ctrl-right = Ctrl+Derecha
key-help-key-backspace = Retroceso
key-help-key-up-down = Arriba / Abajo
key-help-key-hold = Mantén pulsado el vídeo
key-help-key-page = RePág / AvPág
key-help-key-home-end = Inicio / Fin
key-help-key-escape = Esc
key-help-key-alt-left = Alt+Izquierda
key-help-key-alt-right = Alt+Derecha
key-help-key-shift-f10 = Mayús+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / o Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+Espacio
key-help-key-shift-space = Mayús+Espacio
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = Reproducir o pausar
key-help-seek-5 = Saltar 5 s
key-help-seek-10 = Saltar 10 s
key-help-skip = Saltar la intro o el outro, o avanzar 90 s
key-help-frame-step = Un fotograma atrás o adelante
key-help-speed = Más lento o más rápido, en pasos de 0,25
key-help-normal-speed = Velocidad normal
key-help-volume = Subir o bajar el volumen 5
key-help-mute = Silenciar
key-help-subtitles-toggle = Activar o desactivar subtítulos
key-help-subtitle-delay = Retardo de subtítulos 100 ms antes o después
key-help-audio-delay = Retardo de audio 100 ms antes o después
key-help-hold-speed = Velocidad 2× mientras se mantiene
key-help-screenshot = Guardar una captura en Imágenes
key-help-episode = Episodio siguiente o anterior
key-help-chapter = Capítulo anterior o siguiente
key-help-start-end = Ir al principio o al outro
key-help-fullscreen = Pantalla completa
key-help-escape-player = Cerrar lo abierto, o salir de pantalla completa, o salir del reproductor
key-help-toggle-list = Mostrar u ocultar esta lista
key-help-library-search = Biblioteca y búsqueda
key-help-search-page = Buscar en esta página
key-help-activity = Actividad
key-help-settings = Ajustes
key-help-quit = Salir
key-help-forward = Adelante
key-help-escape-app = Cerrar lo abierto, o volver
key-help-context-menu = El menú del clic derecho
key-help-pick-card = Seleccionar una tarjeta para actuar sobre varias
key-help-pick-range = Seleccionar todas las tarjetas hasta esta
key-help-pick-all = Seleccionar todas las tarjetas visibles

## SettingsAboutTab

settings-about-title = Acerca de
settings-about-update-failed = La actualización no terminó. Inténtalo de nuevo, o descárgala de la página de la versión.
settings-about-update-ready = { $version } está lista para instalar.
settings-about-update-command = La { $version } está disponible. Actualiza con { $command }
settings-about-update-progress = { $headline }, { $detail }
settings-about-update-source = La { $version } está disponible. Esta copia está compilada desde el código: haz pull y recompila.
settings-about-update-elsewhere = La { $version } está disponible, sin instalador para este ordenador.
settings-about-version = Versión
settings-about-build = Anibeam { $build }
settings-about-whats-new = Novedades
settings-about-install = Instalar { $version }
settings-about-setup = Configuración
settings-about-run-setup = Repetir configuración
settings-about-updates = Actualizaciones
settings-about-stable = Estable
settings-about-nightly = Nightly
settings-about-check-now = Comprobar ahora
settings-about-developer = Opciones de desarrollador
settings-about-credits = Créditos
settings-about-usage = Registro de uso
settings-usage-keep = Guardar un registro de uso local
settings-usage-summary = { $days ->
    [one] { $days } día
   *[other] { $days } días
}, { $events ->
    [one] { $events } registro
   *[other] { $events } registros
}
settings-usage-empty = Nada registrado todavía
settings-usage-download = Descargar
settings-usage-filter = Registro de uso (*.json)
settings-usage-send = Descargar y enviar
settings-usage-clear = Borrar
settings-usage-clear-confirm = ¿Borrar el registro de uso?
settings-usage-preview-title = Lo que se enviará
settings-usage-preview-send = Enviar una vez
settings-usage-saved = Guardado en { $path }
settings-usage-sent = Registro de uso enviado. Gracias.
settings-usage-send-failed = No se pudo enviar el registro de uso: { $error }
settings-usage-send-not-started = No se pudo empezar a enviar. El archivo está guardado en { $path }
settings-usage-cleared = Registro de uso borrado
settings-about-ratings = Valoraciones
settings-about-ratings-helper = Información por cortesía de IMDb (https://www.imdb.com). Usada con permiso.
settings-about-series-helper = AniList y TVmaze. Detalles de episodios e imágenes de ani.zip, con datos de AniDB y TheTVDB. Tiempos de salto de AniSkip.
settings-about-logos-credit = Logos transparentes por cortesía de fanart.tv
settings-about-tmdb-credit = Este producto utiliza la API de TMDB, pero no está respaldado ni certificado por TMDB.
settings-about-contribute = Contribuir
settings-about-help-contribute = Ayudar a contribuir
settings-about-help-translate = Ayudar a traducir
settings-about-legal = Aviso legal y créditos
settings-about-licenses = Licencias de código abierto
settings-about-privacy-policy = Política de privacidad
settings-about-link-website = Sitio web
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = Reproductor
settings-tracking-title = Seguimiento
settings-tracking-behavior = Comportamiento
settings-tracking-update-after-watching = Actualizar progreso al terminar de ver
settings-tracking-open-menu-on-add = Abrir menú de seguimiento al añadir a la biblioteca
settings-tracking-show-airing-time = Mostrar hora de emisión del próximo episodio
settings-connections-title = Conexiones
settings-connections-tailnet-details = Direcciones y dispositivos de Tailnet
settings-connections-open-advanced = Abrir en Avanzado

## SettingsPluginsTab

settings-plugins-title = Complementos
settings-plugins-empty = No hay complementos instalados
settings-plugins-languages = Idiomas
settings-plugins-language-progress =
    { $done ->
        [one] { $done } de { $total } traducido
       *[other] { $done } de { $total } traducidos
    }
settings-plugins-language-changes =
    { $count ->
        [one] 1 palabra cambiada
       *[other] { $count } palabras cambiadas
    }
settings-plugins-language-problems =
    { $count ->
        [one] 1 error en los archivos
       *[other] { $count } errores en los archivos
    }
settings-plugins-open-folder = Abrir la carpeta de idiomas
settings-browse-title = Explorar
settings-browse-discovery = Descubrimiento
settings-browse-show-recommended = Mostrar Recomendadas para ti
settings-browse-airing = En emisión
settings-appearance-datetime = Fecha y hora
settings-appearance-time-format = Formato de hora
settings-appearance-date-format = Formato de fecha
settings-appearance-format-system = Sistema
settings-appearance-time-24h = 24 horas
settings-appearance-time-12h = 12 horas
settings-storage-title = Datos y almacenamiento
settings-security-title = Seguridad y privacidad
settings-advanced-title = Avanzado
settings-advanced-tailnet = Tailnet
settings-supporters-title = Colaboradores
settings-supporters-ways = Apoyar a Anibeam
settings-supporters-coming-soon = Próximamente
settings-supporters-contact = Comunidad
settings-supporters-join-discord = Unirse a Discord

## SettingsPlaybackTab

settings-playback-title = Reproducción
settings-playback-skip-intros = Saltar intros
settings-playback-skip-intros-tip = Pasa el opening automáticamente cuando se conoce su momento. Un botón Deshacer te lleva de vuelta.
settings-playback-skip-outros = Saltar outros
settings-playback-skip-outros-tip = Pasa el ending y los créditos automáticamente cuando se conoce su momento. Un botón Deshacer te lleva de vuelta.
settings-playback-name-next = Mostrar el título del siguiente episodio
settings-playback-name-next-tip = Desactivado, el botón de siguiente episodio cerca del final muestra solo el número para evitar spoilers.
settings-playback-crop-bars = Recortar barras negras
settings-playback-crop-bars-tip = Quita las barras del propio vídeo para que la imagen ocupe más pantalla. No se pierde nada de la imagen real.
settings-playback-languages = Idiomas
settings-playback-subtitle-languages = Idiomas de subtítulos
settings-playback-subtitle-languages-tip = Cada episodio empieza con el primer idioma de tu lista para el que el archivo tenga subtítulos.
settings-playback-audio-languages = Idiomas de audio
settings-playback-audio-languages-tip = Cada episodio empieza con el primer idioma hablado de tu lista que tenga el archivo.
settings-playback-language-more = Más
settings-playback-language-up = Subir { $language }
settings-playback-language-remove = Quitar { $language }
settings-playback-language-files = { $count ->
    [one] { $count } archivo: { $spellings }
   *[other] { $count } archivos: { $spellings }
}
settings-playback-scan = Revisar biblioteca
settings-playback-scan-tip = Lee qué idiomas de subtítulos y audio tienen tus vídeos para que puedas elegirlos. No modifica ningún archivo.
settings-playback-scan-stop = Detener revisión
settings-playback-discord = Mostrar lo que ves en Discord
settings-playback-discord-check-failed = Anibeam no pudo comprobar Discord ahora mismo. Inténtalo de nuevo en un momento.
settings-playback-discord-unavailable = Esta versión no tiene aplicación de Discord.
settings-playback-discord-connected = Conectado a Discord
settings-playback-discord-not-connected = Sin conectar
settings-playback-discord-no-discord = No se encontró Discord
settings-playback-discord-refused = Discord lo rechazó: { $reason }
discord-ask-wants = { $name } quiere unirse
discord-ask-start-room = Abrir sala
discord-ask-let-in = Dejar entrar
discord-ask-no = No
settings-playback-discord-blocked = Bloqueados en Discord
room-panel-discord = En Discord
room-panel-discord-open = Abierta
room-panel-discord-invite = Solo con invitación
room-panel-control = Quién controla la reproducción
room-panel-control-everyone = Todos
room-panel-control-host = Solo el anfitrión
room-panel-control-about = Define quién puede reproducir, pausar y saltar para toda la sala
room-panel-control-about-episode = Solo el anfitrión elige qué episodio ve la sala
settings-playback-advanced = Avanzado
settings-playback-my-mpv = Usar mis ajustes de mpv
settings-playback-no-mpv-conf = No se encontró ningún archivo de ajustes de mpv. Pon tus opciones en mpv.conf y activa esto.

## SliderRow

slider-row-spoken-unit = { $name }, en { $unit }
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = Cuentas
settings-accounts-syncing = Sincronizando tus listas
settings-accounts-synced = Listas sincronizadas
settings-accounts-lists = Tus listas de anime
settings-accounts-progress = Progreso
settings-accounts-main-list = Lista principal
settings-accounts-local-lists = Listas en este ordenador
settings-accounts-local-lists-helper =
    { $count ->
        [one] Una serie tiene
       *[other] { $count } series tienen
    } un estado o una nota solo aquí.
settings-accounts-nothing-to-move = No queda nada que pasar
settings-accounts-sync-now = Sincronizar ahora
settings-accounts-move-on-hold = Pasar a En espera
settings-accounts-after-line = Días sin reproducir un episodio
settings-accounts-days-unit = días

## SettingsAccountsTab: the phone app

settings-phone-online = En línea
settings-phone-offline = Sin conexión
settings-phone-untrusted = Sin acceso a este ordenador
settings-phone-stream = Emitir episodios
settings-phone-host-service = Servicio host
settings-tailnet-home-network = Compartir en la red doméstica
settings-phone-not-running = Detenido
settings-phone-running = En marcha
settings-phone-copy-command = Copiar comando
settings-phone-command-copied = Comando copiado
settings-phone-nobody = Sin acceso: Tailscale no indicó ningún usuario para este dispositivo
settings-phone-people = Personas
settings-phone-own-profile = Perfil de este ordenador
settings-phone-person-own-devices =
    { $count ->
        [0] Este ordenador
        [one] Este ordenador y { $count } dispositivo
       *[other] Este ordenador y { $count } dispositivos
    }
settings-phone-person-devices =
    { $count ->
        [one] { $count } dispositivo
       *[other] { $count } dispositivos
    }
settings-phone-devices = Dispositivos en tu tailnet
settings-phone-address-copied = Dirección copiada

## SettingsConnectionsTab: host

settings-host-title = Host
settings-computers-title = Ordenadores
settings-computers-intro = Otros ordenadores con Anibeam cuyas bibliotecas lee este. Añade uno con la dirección que muestran sus ajustes de Host.
settings-computers-address = Dirección, como desk:8790
settings-computers-add = Añadir
settings-computers-none = Aún no hay ordenadores añadidos.
settings-computers-test = Probar
settings-computers-testing = Probando…
settings-computers-pair = Emparejar
settings-computers-forget = Olvidar
settings-computers-forget-question = ¿Dejar de leer { $name }?
settings-computers-state-unread = Sin leer todavía
settings-computers-state-online = En línea · { $series } series · { $episodes } episodios
settings-computers-state-offline = No disponible
settings-computers-state-pair-first = Empareja para leerlo
settings-computers-paired = Emparejado
settings-computers-unpaired = Empareja para enviar y editar
settings-computers-test-serving = { $name } comparte { $series } series y { $episodes } episodios con este ordenador.
settings-computers-test-not-sharing = { $name } respondió, pero no comparte su biblioteca: { $reason }
settings-computers-test-needs-pairing = Ese ordenador solo responde una vez emparejado. Empareja primero.
settings-computers-test-refused = Ese ordenador lo rechazó: { $reason }
settings-computers-test-unreachable = No se pudo conectar: { $reason }
settings-computers-test-not-anibeam = Eso no es Anibeam: { $reason }
settings-computers-pair-title = Emparejar con { $host }
settings-computers-pair-code = Comprueba que { $host } muestra este código y elige Confiar en ambos ordenadores.
settings-computers-pair-trust = Confiar
settings-computers-pair-waiting = Esperando a que { $host } confíe en este ordenador…
settings-computers-pair-done = Emparejado con { $host }.
settings-computers-pair-declined = El otro ordenador no confió en el emparejamiento.
settings-computers-pair-failed = No se pudo emparejar con ese ordenador: { $reason }
settings-computers-default = Mostradas por defecto
settings-computers-default-line = Las bibliotecas que muestran Biblioteca e Inicio al abrir Anibeam.
library-picker-button = Mostrar bibliotecas
library-picker-title = Bibliotecas mostradas
library-picker-here = Este ordenador
library-picker-away = No disponible, muestra lo último que tenía
library-picker-fallback = Se muestra porque no se pudo leer ninguna otra biblioteca
settings-host-switch = Alojar tu biblioteca para otros dispositivos
settings-host-starting = Iniciando
settings-host-stopping = Deteniendo
settings-host-failed = No se pudo iniciar: { $reason }
settings-host-stop-failed = No se pudo detener: { $reason }
settings-host-failed-unknown = error desconocido
settings-host-on-while-open = Activo solo mientras Anibeam está abierto
settings-host-running = En marcha, incluso al cerrar sesión y reiniciar
settings-host-running-session = En marcha solo mientras tengas sesión abierta
settings-host-reach = Dispositivos que pueden ver
settings-host-reach-none = Aún no hay otros dispositivos en tu tailnet

## SettingsAboutTab: the questions people ask most

settings-about-help = Ayuda
settings-help-folders = ¿Cómo deben ser mis carpetas?
settings-help-more = ¿Otra cosa?
settings-help-report = Notificar un fallo

## SettingsPlaybackTab: subtitles

settings-subtitles-title = Subtítulos
settings-subtitles-reset-done = Estilo de subtítulos restablecido
settings-subtitles-size = Tamaño
settings-subtitles-position = Posición
settings-subtitles-top = Arriba
settings-subtitles-middle = Centro
settings-subtitles-bottom = Abajo
settings-subtitles-styled = Subtítulos con estilo
settings-subtitles-styled-tip = Algunos subtítulos traen sus propias fuentes, colores y tamaños. Elige cuánto de eso conservar.
settings-subtitles-as-made = Tal cual
settings-subtitles-as-made-tip = Exactamente como los hizo su autor. No se aplica ninguno de tus ajustes de arriba.
settings-subtitles-size-only = Mi tamaño
settings-subtitles-size-only-tip = Mantiene las fuentes y colores del autor, pero con tu tamaño y posición.
settings-subtitles-mine = Mi estilo
settings-subtitles-mine-tip = Usa tu fuente, colores y tamaño para lo que se dice. Los carteles en pantalla se quedan tal cual.
settings-subtitles-font = Fuente
settings-subtitles-font-default = Predeterminada
settings-subtitles-font-search = Buscar fuentes
settings-subtitles-bold = Negrita
settings-subtitles-text-colour = Color del texto
settings-subtitles-outline = Contorno
settings-subtitles-outline-colour = Color del contorno
settings-subtitles-shadow = Sombra
settings-subtitles-box = Caja de fondo
settings-subtitles-start-over = Restablecer estilo de subtítulos
settings-subtitles-reset = Restablecer
privacy-hidden-name = Oculto

## SettingsAboutTab: storage and backup

settings-data-backed-up = Copia guardada en { $path }
settings-data-restore-finished = Restauración terminada
settings-data-images-removed =
    { $count ->
        [one] { $count } imagen eliminada
       *[other] { $count } imágenes eliminadas
    }
settings-data-summary = { $parts }.
settings-data-summary-folders =
    { $count ->
        [one] { $count } carpeta añadida
       *[other] { $count } carpetas añadidas
    }
settings-data-summary-series = { $count } series creadas
settings-data-summary-matches =
    { $count ->
        [one] { $count } reconocimiento aplicado
       *[other] { $count } reconocimientos aplicados
    }
settings-data-summary-views =
    { $views ->
        [one] { $views } visionado
       *[other] { $views } visionados
    } y { $episodes ->
        [one] { $episodes } episodio terminado
       *[other] { $episodes } episodios terminados
    } combinados
settings-data-summary-resume-points =
    { $count ->
        [one] { $count } punto de reanudación combinado
       *[other] { $count } puntos de reanudación combinados
    }
settings-data-summary-accounts =
    { $count ->
        [one] { $count } cuenta de lista importada
       *[other] { $count } cuentas de lista importadas
    }
settings-data-summary-fixes =
    { $count ->
        [one] Se aplicaron correcciones guardadas a { $count } archivo.
       *[other] Se aplicaron correcciones guardadas a { $count } archivos.
    }
settings-data-summary-unavailable =
    { $count ->
        [one] { $count } carpeta no se encontró en este ordenador.
       *[other] { $count } carpetas no se encontraron en este ordenador.
    }
settings-data-summary-left-out = Omitido: { $fields }.
settings-data-backup = Copia de seguridad
settings-data-back-up-library = Hacer copia de la biblioteca
settings-data-last-written = Última copia en { $path }
settings-data-open-folder = Abrir carpeta
settings-data-private = Incluir inicios de sesión, guardados como texto plano
settings-data-restore-from = Restaurar una copia
settings-data-image-cache = Caché de imágenes
settings-data-cache-unmeasured = No se pudo medir la caché de imágenes
settings-data-cache-size =
    { $count ->
        [one] { $size } en { $count } imagen
       *[other] { $size } en { $count } imágenes
    }
settings-data-cache-empty = No hay imágenes en caché
settings-data-remove-images =
    { $count ->
        [one] ¿Eliminar { $count } imagen?
       *[other] ¿Eliminar { $count } imágenes?
    }
settings-data-files = Dónde guarda Anibeam sus archivos
settings-data-files-database = Base de datos de la biblioteca
settings-data-files-data = Datos
settings-data-files-settings = Ajustes
settings-data-files-cache = Caché
settings-data-backup-filter = Copia de Anibeam (*.json)
settings-data-all-files-filter = Todos los archivos (*)
settings-data-backing-up = Haciendo copia
settings-data-restoring = Restaurando

## SettingsLibraryTab

settings-library-title = Biblioteca
settings-library-not-scanned = Aún sin revisar
settings-library-scan-nothing-changed = No cambió nada
settings-library-scan-added = { $count } añadidas
settings-library-scan-changed = { $count } cambiadas
settings-library-scan-removed = { $count } quitadas
settings-library-scan-in-folder = { $folder }: { $what }
settings-library-tried-first = Primero
settings-library-tried-second = Segundo
settings-library-tried-third = Tercero
settings-library-tried-fourth = Cuarto
settings-library-tried-nth = { $number }.º
settings-library-folders = Carpetas
settings-library-rescan-started = Relectura iniciada
settings-library-load-failed = No se pudieron leer tus carpetas
settings-library-scanned = Revisada { $when }
settings-library-add-a-folder = Añadir una carpeta
settings-library-scan-all = Revisar todo
settings-library-scan-started = Revisión iniciada
settings-library-matching = Reconocimiento
settings-library-try-first = Probar primero
settings-library-check-matches = Revisar el reconocimiento
settings-library-show-hidden = Mostrar series ocultas
settings-library-hidden-from-airing = Ocultas en En emisión
settings-library-hidden-from-airing-empty = Aún nada
settings-library-show-again = Volver a mostrar
settings-hidden-airing-filter = Filtrar títulos
settings-hidden-airing-ended =
    { $count ->
        [one] Una serie que dejó de emitirse salió de la lista
       *[other] { $count } series que dejaron de emitirse salieron de la lista
    }
settings-library-calendar-feed = Horarios de emisión en un calendario
settings-library-calendar-file = Archivo de calendario
settings-library-path-copied = Ruta copiada
settings-library-open-folder = Abrir carpeta
settings-library-notifications = Notificaciones
settings-library-shows = Series
settings-library-notify-new = Avisarme de nuevos episodios
settings-library-folder-added = Carpeta añadida, revisando

## SettingsAppearanceTab

settings-appearance-language = Idioma
settings-appearance-title-language = Mostrar títulos en
settings-appearance-series-logos = Mostrar logos en lugar de títulos
settings-appearance-logo-language = Idioma de los logos
settings-appearance-logo-language-titles = Como los títulos
settings-appearance-logo-language-english = Inglés
settings-appearance-logo-language-japanese = Japonés
settings-appearance-fanart-key = Clave de fanart.tv
settings-appearance-fanart-key-placeholder = Clave personal
settings-appearance-fanart-key-saved = Clave guardada
settings-appearance-fanart-key-removed = Clave quitada
settings-appearance-title-language-english = Inglés
settings-appearance-language-system = Igual que el sistema ({ $language })
settings-appearance-text-smaller = Menor
settings-appearance-text-normal = Normal
settings-appearance-text-large = Grande
settings-appearance-text-larger = Mayor
settings-appearance-text-largest = Máximo
settings-appearance-title = Apariencia
settings-appearance-mode = Modo
settings-appearance-mode-dark = Oscuro
settings-appearance-mode-light = Claro
settings-appearance-mode-system = Sistema
settings-appearance-theme-desktop = Escritorio
settings-appearance-theme = Tema
settings-theme-create = Crear el tuyo
settings-theme-edit = Editar tema
settings-theme-name = Nombre
settings-theme-default-name = Mi tema
settings-theme-background = Fondo
settings-theme-accent = Acento
settings-theme-more = Más colores
settings-theme-surface = Paneles
settings-theme-raised = Paneles elevados
settings-theme-lines = Líneas
settings-theme-text = Texto
settings-theme-text-dim = Texto tenue
settings-theme-red = Rojo
settings-theme-orange = Naranja
settings-theme-yellow = Amarillo
settings-theme-green = Verde
settings-theme-teal = Verde azulado
settings-theme-blue = Azul
settings-theme-purple = Morado
settings-theme-hue = Tono
settings-theme-shade = Tonalidad
settings-theme-hex = Código de color
settings-theme-delete-ask = ¿Eliminar { $name }?
settings-theme-taken-light = { $name } ya tiene una versión clara
settings-theme-taken-dark = { $name } ya tiene una versión oscura
settings-theme-save-failed = No se pudo guardar el tema
settings-appearance-app-icon = Icono de la app
settings-appearance-icon-default = Estándar
settings-appearance-icon-default-name = Icono estándar de la app
settings-appearance-icon-dark = Oscuro
settings-appearance-icon-dark-name = Icono oscuro de la app
settings-appearance-size-motion = Tamaño y movimiento
settings-appearance-text-size = Tamaño del texto
settings-appearance-density = Densidad
settings-appearance-density-compact = Compacta
settings-appearance-density-normal = Normal
settings-appearance-density-comfortable = Cómoda
settings-appearance-poster-size = Tamaño de los carteles
settings-appearance-poster-small = Pequeño
settings-appearance-poster-medium = Mediano
settings-appearance-poster-large = Grande
settings-appearance-grid-display = Títulos
settings-appearance-grid-compact = En el cartel
settings-appearance-grid-comfortable = Bajo el cartel
settings-appearance-out-now = Estilo de "Disponibles" en En emisión
settings-appearance-out-now-cards = Tarjetas
settings-appearance-out-now-list = Lista
settings-appearance-out-now-grid = Tamaño de la cuadrícula de "Disponibles"
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = Movimiento
settings-appearance-motion-full = Completo
settings-appearance-motion-reduced = Reducido

## FeedPage

feed-title = Feed
feed-aired = { $episode } se emitió { $when }
feed-downloaded = Archivo descargado { $when }
feed-section-this-week = Esta semana
feed-section-earlier = Antes
feed-latest-out = El último salió { $when }
feed-section-coming-soon = Próximamente
feed-this-week-count = { $count } esta semana
feed-section-everything-else = Todo lo demás
feed-out-this-week = { $count } salen esta semana
feed-nothing-scheduled = Aún no hay nada programado.
feed-next = Siguiente: { $title } en { $countdown }
feed-nothing-new = Nada nuevo esta semana.
feed-new-this-week =
    { $count ->
        [one] { $count } episodio nuevo esta semana.
       *[other] { $count } episodios nuevos esta semana.
    }
feed-sort-recent = Recién salidos
feed-sort-upcoming = Próximamente
feed-failed-title = El feed no se cargó
feed-empty-title = Aún no hay nada aquí
feed-add-folder = Añadir una carpeta
feed-airing-now = En emisión

## RecommendedPage

recommended-title = Recomendadas para ti
recommended-ranked-minutes = Orden: hace { $minutes }m
recommended-ranked-hours = Orden: hace { $hours }h
recommended-ranked-days = Orden: hace { $days }d
recommended-scope-name = Recomendadas de
recommended-scope-all = Todo
recommended-scope-library = En la biblioteca
recommended-scope-list = En la lista
recommended-ranking = Ordenando
recommended-rank-again = Volver a ordenar
recommended-no-scores-title = Puntúa antes algunas series
recommended-no-list-title = Aún no hay nada de lo que aprender
recommended-never-fitted-title = Ordenando tus series
recommended-nothing-left-title = No queda nada aquí

## MoveListsSheet

move-lists-moving =
    { $count ->
        [one] Pasando 1 serie a { $site }
       *[other] Pasando { $count } series a { $site }
    }
move-lists-score = nota { $score }
move-lists-title = Pasa tu lista a { $site }
move-lists-head-show = Serie
move-lists-head-here = En este ordenador
move-lists-head-tracker = En { $site } ahora
move-lists-nothing = Nada
move-lists-not-on-list = No está en tu lista
move-lists-not-now = Ahora no
move-lists-move =
    { $count ->
        [one] Pasar 1 serie
       *[other] Pasar { $count } series
    }

## StatsPage

stats-title = Estadísticas
stats-month-jan = Ene
stats-month-feb = Feb
stats-month-mar = Mar
stats-month-apr = Abr
stats-month-may = May
stats-month-jun = Jun
stats-month-jul = Jul
stats-month-aug = Ago
stats-month-sep = Sept
stats-month-oct = Oct
stats-month-nov = Nov
stats-month-dec = Dic
stats-nothing-yet = Aún nada
stats-ranked-episodes =
    { $count ->
        [one] { $count } ep
       *[other] { $count } eps
    }
stats-empty-title = Aún no has visto nada
stats-open-library = Biblioteca
stats-hours-watched = horas vistas
stats-episodes-label =
    { $count ->
        [one] episodio
       *[other] episodios
    }
stats-series-finished = series terminadas
stats-none = Ninguno
stats-busiest-month = mes con más actividad
stats-by-month = Por mes
stats-month-hours = { $hours } h
stats-top-genres = Géneros principales
stats-top-studios = Estudios principales
stats-seasons-watched = Temporadas vistas
stats-most-watched = Lo más visto
stats-recap-title = Mi año en anime
stats-recap-hours = horas
stats-recap-episodes = episodios
stats-recap-top-genre = género principal
stats-save-image = Guardar como imagen
stats-save-dialog-title = Guardar el resumen
stats-save-filter-png = Imagen PNG (*.png)
stats-recap-saved = Resumen guardado
stats-recap-save-failed = No se pudo guardar el resumen
stats-score-distribution = Distribución de notas
stats-average-score = Media { $score }

## TrackerRow

tracker-row-connected = Conectado como { $user }, sincronizado { $when }
tracker-row-unknown-user = ?
tracker-row-never = nunca
tracker-row-waiting = Esperando a que apruebes en el navegador
tracker-row-not-connected = Sin conectar
tracker-row-link = Conectar
tracker-row-open-again = Volver a abrir
tracker-row-open-again-tip = Volver a abrir la página de inicio de sesión
tracker-row-disconnect = Desconectar
tracker-row-disconnect-question = ¿Desconectar { $name }? Se eliminará tu inicio de sesión.
tracker-row-secret-saved = Hay un secreto de cliente guardado para esta app.
tracker-row-remove-secret = Quitarlo
tracker-row-secret-removed = Secreto de cliente quitado
tracker-row-add-secret = Añadir secreto de cliente
tracker-row-secret-placeholder = Secreto de cliente
tracker-row-save-connect = Guardar y conectar

## RemoveSheet

remove-unsubscribe-delete = Cancelar suscripción y eliminar
remove-unsubscribe-torrents = Cancelar suscripción y quitar torrents
remove-unsubscribe = Cancelar suscripción
remove-delete-files = Quitar y eliminar archivos
remove-torrents =
    { $count ->
        [one] Quitar el torrent
       *[other] Quitar torrents
    }
remove-also-torrents =
    { $count ->
        [one] Quitar también su torrent
       *[other] Quitar también sus { $count } torrents
    }
remove-also-torrents-keep-files =
    { $count ->
        [one] Quitar también su torrent y conservar los archivos
       *[other] Quitar también sus { $count } torrents y conservar los archivos
    }
remove-also-trash = Mover también { $where } a la papelera
remove-files-default-where = lo que descargaron los torrents

## NotesSheet

notes-title = Notas
notes-placeholder = Por dónde ibas, quién la recomendó, qué lanzamiento obtener
notes-over-limit = { $count } caracteres por encima del límite

## RecommendationCard

recommendation-card-available = Disponible
recommendation-card-open-library = Abrir { $title } en tu biblioteca
recommendation-card-open-anilist = Abrir { $title } en AniList

## SearchField

search-field-placeholder = Buscar títulos o carpetas
search-field-hint = / o Ctrl+K
search-field-clear = Borrar la búsqueda

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent } %
recommended-hover-hidden-tags =
    { $count ->
        [one] Coincide con una etiqueta oculta que te gusta
       *[other] Coincide con { $count } etiquetas ocultas que te gustan
    }
recommended-hover-because = Porque viste

## PersonCard

person-card-unknown = Desconocido
person-card-role-main = Principal
person-card-role-supporting = Secundario
person-card-role-background = Fondo
person-card-the-character = el personaje
person-card-open = Abrir { $name } en AniList

## StatusDot

status-dot-on-list = En tu lista: { $status }

## TrackerNudge

tracker-nudge-title = Marca episodios en tu lista de anime mientras ves
tracker-nudge-connect-anilist = Conectar AniList
tracker-nudge-connect-mal = Conectar MyAnimeList
tracker-nudge-not-now = Ahora no

## RecommendedCard

recommended-card-spoken = { $title }, { $percent } por ciento para ti
recommended-card-forecast = { $percent } %
recommended-card-in-library = En la biblioteca

## InlineConfirm

inline-confirm-keep = Conservar

## Tokens

tokens-cube-watched-tracked = Visto, registrado en línea
    .inline = visto, registrado en línea
tokens-cube-watched-here = Visto aquí, aún sin registrar
    .inline = visto aquí, aún sin registrar
tokens-cube-on-disk = En el disco
    .inline = en el disco
tokens-cube-downloading = Descargando
    .inline = descargando
tokens-cube-missing = Falta
    .inline = falta
tokens-cube-error = Error
    .inline = error
tokens-cube-not-downloaded = Sin descargar
    .inline = sin descargar
tokens-cube-not-aired = Aún sin emitir
    .inline = aún sin emitir
tokens-cube-available = Disponible
    .inline = disponible
tokens-cube-picked = Elegido para obtener
    .inline = elegido para obtener
tokens-cube-already-on-disk = Ya en el disco
    .inline = ya en el disco
tokens-cube-no-release = Sin lanzamiento
    .inline = sin lanzamiento

## Card

card-not-interested = No me interesa
card-no-poster = Sin cartel
card-tag-new = Nuevo
card-tag-downloading = Descargando
card-tag-hidden = Oculto
place-on-host = En { $device }
place-also-on-host = También en { $device }
place-on-hosts =
    { $count ->
        [one] En { $count } ordenador
       *[other] En { $count } ordenadores
    }
place-also-on-hosts =
    { $count ->
        [one] También en { $count } ordenador
       *[other] También en { $count } ordenadores
    }
downloads-target = Descargar en
downloads-target-here = Este dispositivo
frame-send-to-host = Enviar a { $device }
frame-sending-to-host = Enviando a { $device }
frame-sent-to-host = { $device } tiene tu progreso
frame-sent-to-host-copied = { $device } tiene el episodio y tu progreso
send-to-host-title = Enviar { $episode } a { $device }
send-to-host-progress = Tu progreso
send-to-host-copy = Copiar el archivo
send-to-host-send = Enviar
card-watched-of = { $watched } de { $total }
card-watched-of-estimate = { $watched } de { $total }+
card-watched = { $watched } vistos
card-files =
    { $count ->
        [one] { $count } archivo
       *[other] { $count } archivos
    }
card-predicted = previsto { $time }
card-countdown-days = { $days } d { $hours } h
card-countdown-hours = { $hours } h { $minutes } min
card-countdown-minutes = { $minutes } min
card-season-span = T{ $season } { $span }
card-episode-next = Siguiente: episodio { $number }

## PagePlaceholder

page-placeholder-coming-soon = Próximamente

## ErrorLine

error-line-hide-details = Ocultar detalles
error-line-details = Detalles
error-line-details-tip = Muestra qué falló, palabra por palabra, y cópialo
error-line-copied = Copiado.

## Readouts (apps/desktop/src/format.rs): times, countdowns and lengths

fmt-just-now = justo ahora
fmt-now = ahora
fmt-ago = hace { $span }
fmt-in = en { $span }
fmt-seconds-short = { $n } s
fmt-minutes-short = { $n } min
fmt-hours-short = { $n } h
fmt-days-short = { $n } d
fmt-months-short = { $n } meses
fmt-years-short = { $n } a
fmt-years-months-short = { $years } a { $months } meses
fmt-countdown-days = { $d } d { $h } h { $m } min
fmt-countdown-hours = { $h } h { $m } min
fmt-countdown-days-seconds = { $d } d { $h } h { $m } min { $s } s
fmt-countdown-hours-seconds = { $h } h { $m } min { $s } s
fmt-countdown-minutes-seconds = { $m } min { $s } s
fmt-runtime-minutes = { $m } min
fmt-runtime-hours = { $h } h
fmt-runtime-hours-minutes = { $h } h { $m } min
fmt-episode = Episodio
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = Episodios { $first } a { $through }

## apps/desktop/src/problem.rs: every call error in a person's words, what happened and what to do

problem-report = Inténtalo de nuevo. Si sigue pasando, notifícalo desde el registro de actividad.
problem-try-later = Inténtalo más tarde.
problem-torrent-unreachable = El cliente de torrents no respondió.
problem-torrent-unauthorized = El cliente de torrents rechazó el inicio de sesión.
problem-torrent-not-running = El cliente de torrents no está en marcha.
problem-torrent-missing = El cliente de torrents no está instalado.
problem-torrent-failed = El cliente de torrents no pudo hacer eso.
problem-downloads-unreachable-next = Comprueba que esté en marcha y que su dirección sea correcta en Ajustes > Descargas.
problem-downloads-unauthorized-next = Revisa el usuario y la contraseña en Ajustes > Descargas.
problem-downloads-not-running-next = Inícialo desde Ajustes > Descargas.
problem-downloads-missing-next = Abre Ajustes > Descargas para configurarlo.
problem-trash = { -app-name } no pudo mover los archivos a la papelera.
problem-trash-next = Comprueba que los archivos sean tuyos y que el disco no sea de solo lectura.
problem-source-list = Esa lista de fuentes no funcionó.
problem-source-list-next = Revisa su dirección en Ajustes > Descargas > Listas de fuentes.
problem-remote-unreachable = { $name } no respondió.
problem-remote-unreachable-next = Puede que el sitio esté caído. Inténtalo más tarde, o busca en otra fuente.
problem-remote-unauthorized = { $name } rechazó la clave.
problem-remote-unauthorized-next = Actualiza su clave en Ajustes > Descargas > Listas de fuentes.
problem-remote-failed = { $name } no pudo hacer eso.
problem-remote-failed-next = Inténtalo más tarde, o busca en otra fuente.
problem-provider-sign-in = { $name } rechazó el inicio de sesión de { -app-name }.
problem-provider-sign-in-next = Vuelve a conectarlo en Ajustes > Cuentas.
problem-provider-turned-away = { $name } denegó el acceso a { -app-name }.
problem-provider-busy = { $name } está ocupado ahora mismo.
problem-provider-busy-next = Espera un minuto y vuelve a intentarlo.
problem-provider-no-answer = { $name } no respondió.
problem-provider-no-answer-next = Comprueba tu conexión a internet y vuelve a intentarlo.
problem-provider-trouble = { $name } tiene problemas ahora mismo.
problem-provider-trouble-next = Inténtalo dentro de unos minutos.
problem-provider-rejected = { $name } no aceptó eso.
problem-not-found = { -app-name } ya no encuentra eso.
problem-not-found-next = Puede que se haya quitado. Prueba a recargar la página.
problem-invalid-next = Revísalo y vuelve a intentarlo.
problem-unavailable = Ahora mismo no se puede acceder a esa carpeta.
problem-unavailable-next = Conecta su disco o revisa la carpeta en Ajustes > Biblioteca.
problem-not-connected = { $tracker } no está conectado.
problem-not-connected-next = Conéctalo en Ajustes > Cuentas.
problem-io = { -app-name } no pudo leer o escribir un archivo.
problem-io-next = Comprueba que el disco tenga espacio y que la carpeta sea tuya, y vuelve a intentarlo.
problem-storage = { -app-name } no pudo guardar tu biblioteca.
problem-storage-next = Comprueba que el disco tenga espacio y vuelve a intentarlo.
problem-keyring = El almacén de contraseñas del sistema no respondió.
problem-keyring-next = Desbloquea el llavero de tu escritorio y vuelve a intentarlo.
problem-unsupported = { -app-name } aún no puede hacer eso aquí.
problem-version = Esta copia viene de un { -app-name } más nuevo.
problem-version-next = Actualiza { -app-name } en Ajustes > Acerca de y vuelve a importarla.
problem-internal = Algo falló dentro de { -app-name }.
problem-downloading-next = Se reproduce cuando termine la descarga.
problem-refused-hidden = Esa serie está oculta.
problem-refused-hidden-next = Muéstrala primero desde su página.
problem-refused-no-match = Esa serie aún no está reconocida.
problem-refused-no-match-next = Reconócela primero en Info de la serie.
problem-refused-not-newer = Tu lista ya va por delante de este episodio.
problem-refused-extra = Ese archivo es un extra, no un episodio.
problem-refused-unmatched = Ese archivo no está asociado a ningún episodio.
problem-refused-unmatched-next = Corrígelo desde la página de la serie, en Corregir.
problem-refused-on-disk = Ese archivo solo está en este ordenador.

## apps/desktop/src/library_view.rs: the library page's section titles and the one fact under each

library-view-airing = En emisión
library-view-no-date = Sin fecha
library-view-type-tv = TV
library-view-type-movies = Películas
library-view-type-extras = OVA, ONA y especiales
library-view-type-music = Música
library-view-type-unknown = Desconocido
library-view-no-genre = Sin reconocer
library-view-state-caught-up = Al día
library-view-state-in-progress = En curso
library-view-state-not-started = Sin empezar
library-view-next-episode = Siguiente episodio en { $span }
library-view-in-progress = { $count } en curso
library-view-not-started = { $count } sin empezar
library-view-all-watched = Todo visto
library-view-on-disk =
    { $count ->
        [one] { $count } episodio
       *[other] { $count } episodios
    } en el disco
library-view-dropped-on-disk =
    { $count ->
        [one] { $count } archivo
       *[other] { $count } archivos
    } aún en el disco

## apps/desktop/src/dbus/notify.rs: the desktop notification for a new episode

notify-episode-out = Ya está disponible el episodio { $episode } de { $title }
notify-click-open = Haz clic para abrirlo en { -app-name }
notify-click-get = Haz clic para obtener los episodios en { -app-name }
notify-get-episodes = Obtener episodios

## apps/desktop/src/nowplaying.rs: the second line a media widget shows while an episode plays

now-playing-show-episode = { $show }, { $episode }

## apps/desktop/src/dbus/inhibit.rs: why the screen stays on, as the desktop's power panel shows it

inhibit-reason = Reproduciendo un episodio

## apps/desktop/src/bridge/door.rs: why a value a page sent cannot be used (an error's detail line)

door-not-a-choice = { $value } no es una opción válida
door-tokens-op-empty = una op tokens necesita tokens
door-not-a-refine-op = { $value } no es una op de filtrado
door-limit-too-low = debe ser al menos 1, se recibió { $limit }
door-not-a-torrent-action = { $value } no es una acción de torrent

## apps/desktop/src/bridge/shell.rs: the first-run starter folder and the update notice

shell-starter-folder-failed = No se pudo crear { $folder }: { $error }
shell-update-gone = { -app-name } { $version } ya no está disponible
privacy-show-content = Mostrar contenido
privacy-blurred-content = Contenido oculto, haz clic para mostrar
settings-privacy-title = Privacidad
settings-privacy-mode = Difuminar datos personales
settings-find-privacy =
    .words = privacidad modo streamer difuminar ocultar datos personales correo nombre tailscale dispositivos ip mac dirección ruta grabar
downloads-chip-client-private = Conectado
frame-about-episode = Sobre el episodio
frame-about-file = Sobre el archivo
frame-about-film = Sobre la película
about-episode-title = Título
about-episode-file-name = Nombre del archivo
about-episode-folder = Carpeta
about-episode-size = Tamaño
about-episode-season = Temporada
about-episode-no-season = Ninguna
about-episode-episode = Episodio
about-episode-extra = Extra
about-episode-torrent = Torrent
settings-privacy-off = Visible
settings-privacy-on = Difuminado

## Watch together (#846)

onboarding-step-together = Ver juntos
onboarding-step-host = Host
onboarding-title-together = Ver con amigos
onboarding-title-host = Ver en tus otros dispositivos
onboarding-body-together = Abre una sala desde el reproductor y comparte su código. Cada uno reproduce su propia copia del episodio, y reproducir, pausar y saltar van sincronizados.
onboarding-ready-together = Ver juntos
onboarding-ready-host = Host
onboarding-ready-host-on =
    { $count ->
        [0] Activo, aún sin otros dispositivos
        [one] { $count } dispositivo puede ver
       *[other] { $count } dispositivos pueden ver
    }
onboarding-ready-host-pill = Activo
tour-home-title = Inicio
tour-home-body = Tu punto de partida. Retoma donde lo dejaste y ve tu biblioteca de un vistazo.
tour-open-library-title = Abre tu Biblioteca
tour-open-library-body = Haz clic en Biblioteca en la barra izquierda para explorar todo lo que hay en tus carpetas.
tour-library-tools-title = Filtrar y ordenar
tour-library-tools-body = Busca en tu biblioteca, filtra por estado u ordena por título, puntuación y actividad reciente.
tour-open-airing-title = Revisa En emisión
tour-open-airing-body = Haz clic en En emisión en la barra izquierda para ver el calendario de esta temporada.
tour-airing-title = En emisión esta temporada
tour-airing-body = Explora series en emisión, próximos episodios y elige qué series seguir.
tour-open-downloads-title = Abre Descargas
tour-open-downloads-body = Haz clic en Descargas en la barra izquierda para gestionar búsquedas y suscripciones.
tour-downloads-title = Descargas
tour-downloads-body = Busca en tus fuentes, sigue series en emisión para descargas automáticas y revisa transferencias activas.
tour-together-title = Ver juntos
tour-together-body = Crea o únete a una sala sincronizada de Ver juntos con amigos cuando quieras.
tour-open-settings-title = Abre Ajustes
tour-open-settings-body = Haz clic en Ajustes al fondo de la barra para adaptar Anibeam a tu gusto.
tour-settings-appearance-title = Apariencia
tour-settings-appearance-body = Elige tu tema, modo oscuro o claro, densidad e idioma.
tour-settings-library-title = Carpetas de la biblioteca
tour-settings-library-body = Añade o quita carpetas de anime y gestiona cómo se analiza tu biblioteca.
tour-settings-tracking-title = Seguimiento
tour-settings-tracking-body = Conecta AniList o MyAnimeList para sincronizar automáticamente los episodios vistos.
tour-settings-plugins-title = Complementos
tour-settings-plugins-body = Amplía Anibeam con complementos opcionales cuando quieras. Ya está todo listo para explorar.
tour-click-hint = Haz clic en el botón resaltado (o pulsa Siguiente)
tour-skip = Saltar recorrido
tour-next = Siguiente
tour-done = Entendido
settings-about-tour = Recorrido guiado
settings-about-run-tour = Hacer el recorrido
onboarding-together-you = Tú
onboarding-together-code = Código de sala
onboarding-together-episode = Tu serie, Episodio 3
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = Tu nombre en las salas
onboarding-together-in-sync = Sincronizado
onboarding-host-this-computer = Este ordenador
onboarding-host-sharing = Compartiendo por Tailscale
onboarding-host-sample-phone = Móvil
onboarding-host-sample-laptop = Portátil
onboarding-host-get-tailscale = Obtener Tailscale
rail-room = Ver juntos (Ctrl+J)
rail-room-in = En una sala para ver juntos (Ctrl+J)
rail-join-room = Unirse a sala
rail-in-room = En una sala
rail-support = Apoyar a Anibeam
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = Ver juntos
player-chrome-room = Sala, { $count ->
    [one] 1 persona
   *[other] { $count } personas
}
player-chrome-back = Atrás
player-chrome-previous = Episodio anterior
player-chrome-no-previous = Sin episodio anterior
player-chrome-no-next = Sin episodio siguiente
player-chrome-play = Reproducir
player-chrome-pause = Pausar
player-chrome-next = Siguiente episodio
player-chrome-mute = Silenciar
player-chrome-unmute = Activar sonido
player-chrome-more = Más
room-name-empty = Escribe el nombre que verán los demás en la sala.
room-name-bad = Ese nombre no vale. Usa de 1 a 32 caracteres.
room-error-not-found = Ninguna sala tiene ese código. Compruébalo con quien te lo envió; puede que la sala se haya cerrado.
room-error-full = Esa sala está llena. Caben 10 personas por sala.
room-error-unreachable = No se pudo llegar al servidor de salas. Comprueba tu conexión y vuelve a intentarlo.
room-error-refused = El servidor de salas rechazó la solicitud. Vuelve a intentarlo en un minuto.
room-error-proto = Esa sala usa una versión más nueva de Ver juntos. Actualiza { -app-name } para unirte.
room-error-not-in-room = Ya no estás en esa sala. Abre una o únete a otra.
room-error-bad-code = Un código de sala tiene 6 letras y dígitos, como K7QM2X.
room-error-bad-relay = El servidor de salas en Ajustes > Reproducción no es una dirección web válida. Corrígelo ahí y vuelve a intentarlo.
room-error-cannot-fetch = El anfitrión no puede compartir este episodio ahora. Vuelve a intentarlo cuando regrese a la sala.
room-error-needs-episode = Ese servidor de salas necesita un episodio para abrir una sala. Ábrela desde el reproductor.
room-error-not-host = Solo el anfitrión puede cambiar quién controla la reproducción.
room-panel-title = Ver juntos
room-panel-close = Cerrar
room-panel-reconnecting = Reconectando
room-panel-name-label = Tu nombre en las salas
room-panel-name-placeholder = Tu nombre
room-panel-name-start = Abrir la sala
room-panel-name-join = Unirse a la sala
room-panel-start = Abrir una sala
room-panel-join-label = Código de sala
room-panel-join = Unirse
room-panel-code-label = Código de sala
room-panel-show-code = Mostrar código de sala
room-panel-hide-code = Ocultar código de sala
room-panel-copy = Copiar enlace
room-panel-copy-code = Copiar código de sala
room-panel-qr-plain = Mostrar código QR simple
room-panel-qr-soft = Mostrar código QR estilizado
room-panel-link-copied = Enlace de la sala copiado
room-panel-code-copied = Código de sala copiado
room-panel-watching = { $series }, { $episode }
room-panel-open-episode = Abrir el episodio
room-panel-people = { $count ->
    [one] 1 persona
   *[other] { $count } personas
}
room-panel-host = Anfitrión
room-panel-you = Tú
room-panel-ready = Listo
room-panel-opening = Abriendo
room-panel-missing = No lo tiene
room-panel-offset = Tu desfase
room-panel-offset-earlier = Medio segundo antes
room-panel-offset-later = Medio segundo después
room-panel-seconds = { $value } s
room-panel-suggested = Las intros sugieren { $offset }
room-panel-use-suggested = Usarlo
room-panel-leave = Salir de la sala
room-panel-paste = Pegar y unirse
room-panel-paste-none = Sin código ni enlace de sala
room-panel-edit-name = Cambiar tu nombre
room-panel-leave-question = Si sales y vuelves, ya no serás el anfitrión
room-panel-leave-confirm = Salir
room-panel-leave-stay = Quedarse
room-panel-remove = Quitar de la sala
room-panel-remove-question = ¿Quitar a { $name }?
room-panel-get-media = Obtener episodio
room-panel-downloading = Descargando
room-panel-asking = Preguntando al anfitrión
room-panel-searching = Buscando
room-panel-failed = No se pudo obtener
room-panel-percent = { $percent } %
room-panel-left = quedan { $time }
room-panel-route-swarm = Torrent del anfitrión
room-panel-route-sources = Fuentes propias
room-panel-route-seed = Seed del anfitrión
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }, { $left }
room-panel-peers =
    { $count ->
        [one] { $count } par, { $seeds } compartiendo
       *[other] { $count } pares, { $seeds } compartiendo
    }
room-panel-nothing-picked = Aún no hay nada seleccionado
room-panel-this-episode = Este episodio
room-panel-whole-show = Toda la serie
room-panel-next-one = Y el siguiente
room-panel-next-three = Y los tres siguientes
room-panel-after-this = Y todos los siguientes
room-panel-more-episodes = Más episodios
room-panel-next-one-later = Siguiente episodio
room-panel-next-three-later = Tres siguientes
room-panel-after-this-later = Todos los siguientes
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = { $ready } de { $total } listos, { $percent } %
room-gate-start = Empezar igualmente
room-gate-wait = Esperar a todos
room-gate-waiting = Esperando a todos
player-room-speed = La velocidad la marca la sala
player-room-detach = Dejar de seguir la sala
player-room-resync = Resincronizar
player-room-host-controls = Solo el anfitrión controla la reproducción. Vas por tu cuenta hasta que vuelvas a sincronizar.
settings-find-room-name =
    .words = ver juntos sala nombre amigos
settings-find-room-relay =
    .words = ver juntos sala relay servidor
key-help-key-ctrl-j = Ctrl+J
key-help-room = Ver juntos
settings-playback-together = Ver juntos
settings-playback-room-name = Tu nombre en las salas para ver juntos
settings-playback-room-name-placeholder = Tu nombre
settings-playback-room-relay = Servidor de salas

## Pairing (#557)
pair-ask-wants = { $name } quiere emparejarse
pair-ask-trust = Confiar
pair-ask-refuse = Rechazar
pair-ask-waiting = Esperando a { $name }. Toca Confiar allí.
pair-ask-paired = Emparejado con { $name }
settings-paired-title = Dispositivos emparejados
settings-paired-none = Aún no hay dispositivos emparejados
settings-paired-since = Emparejado desde { $date }
settings-paired-unpair = Desemparejar
onboarding-step-devices = Tus dispositivos
onboarding-title-devices = Ver en tu móvil
onboarding-devices-payoff = Toda tu biblioteca en tu móvil, reproducida desde este ordenador
onboarding-devices-paired = Emparejado con { $name }
onboarding-devices-share = Compartir con mis dispositivos
onboarding-devices-step-open = En tu móvil, abre Anibeam y ve a Más y luego a Ordenador.
onboarding-devices-step-pair = Escribe allí la dirección de este ordenador y toca Emparejar.
onboarding-devices-step-trust = Comprueba que ambos muestran el mismo código y toca Confiar en los dos.
onboarding-devices-your-phone = Tu móvil
onboarding-ready-devices = Tus dispositivos
onboarding-ready-devices-as = Emparejado con { $name }.
# Experimental section: profiles (#1785)
settings-section-experimental = Experimental
settings-about-experimental = Funciones experimentales
settings-experimental-profiles = Perfiles
settings-experimental-profile-devices =
    { $count ->
        [0] Sin dispositivos
        [one] { $count } dispositivo
       *[other] { $count } dispositivos
    }
settings-experimental-profile-no-trackers = Sin trackers
settings-experimental-owner = Este ordenador es de
settings-experimental-owner-nobody = Nadie seleccionado
settings-find-experimental =
    .words = experimental perfiles personas

usage-bar-legend = { $label } { $value }
