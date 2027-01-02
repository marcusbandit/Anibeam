# it translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = Home
nav-library = Libreria
nav-airing = In onda ora
nav-feed = Feed
nav-watching = In visione
nav-stats = Statistiche
nav-metadata = Info serie
nav-downloads = Download
nav-settings = Impostazioni
nav-series = Serie
nav-player = Player
# The control panel of a linked TV (#1977)
nav-cast = Trasmissione
nav-show = Serie
nav-recommended = Consigliati

## StatusStrip

status-strip-errors = { $count ->
    [one] { $count } errore
   *[other] { $count } errori
}

## ScanSummary

scan-summary-nothing = Ancora niente da mostrare
scan-summary-found = { $count ->
    [one] Trovata { $count } serie
   *[other] Trovate { $count } serie
}, { $recognised } riconosciute
scan-summary-found-need = { $count ->
    [one] Trovata { $count } serie
   *[other] Trovate { $count } serie
}, { $recognised } riconosciute, { $need } da abbinare
scan-summary-episodes = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodi
} su disco.
scan-summary-episodes-watched = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodi
} su disco, { $watched } già visti su { $tracker }.
scan-summary-title = Cartella aggiunta
scan-summary-count-found = trovate
scan-summary-count-recognised = riconosciute
scan-summary-count-need = da abbinare
scan-summary-later = Più tardi
scan-summary-match = Abbina { $count }
scan-summary-open-library = Apri la libreria

## UpdateNotice

update-notice-check-failed = Anibeam non è riuscito a controllare gli aggiornamenti. Controlla la connessione a internet e riprova.
update-notice-up-to-date = Anibeam è aggiornato
update-notice-downloading = Download di Anibeam { $version }
update-notice-ready = Anibeam { $version } è pronto
update-notice-failed = L'aggiornamento non è riuscito
update-notice-on-aur = Anibeam { $version } è su AUR
update-notice-in-repo = Anibeam { $version } è nel repository { $manager }
update-notice-out = Anibeam { $version } è disponibile
update-notice-out-titled = Anibeam { $version } “{ $title }” è disponibile
update-notice-progress = { $percent }%, { $got } di { $total } MB
update-notice-from-source = Questa copia è compilata dai sorgenti: fai pull e ricompila
update-notice-no-download = Nessun download disponibile per questo computer
update-notice-retry = Riprova
update-notice-update = Aggiorna
update-notice-restart = Riavvia
update-notice-copied = Copiato
update-notice-copy = Copia
update-notice-release-page = Pagina release
update-notice-later = Più tardi

## WhatsNew

whats-new-title = Novità
whats-new-got-it = Ho capito
whats-new-github = Changelog completo su GitHub

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = d MMM HH:mm
activity-drawer-stage-library = Libreria
activity-drawer-stage-metadata = Metadati
activity-drawer-stage-trackers = Tracker
activity-drawer-stage-franchise = Franchise
activity-drawer-stage-playback = Riproduzione
activity-drawer-stage-store = Archivio
activity-drawer-stage-system = Sistema
activity-drawer-stage-downloads = Download
activity-drawer-level-info = Info
activity-drawer-level-warn = Avviso
activity-drawer-level-error = Errore
activity-drawer-copied-line = Riga copiata
activity-drawer-title = Attività
activity-drawer-copied = Copiato
activity-drawer-copy = Copia
activity-drawer-clear-every = Cancella tutte le righe
activity-drawer-copy-tip = Clicca per copiare la riga
activity-drawer-fold = Comprimi
activity-drawer-empty-technical = Ancora niente nel registro.
activity-drawer-empty = Ancora niente da segnalare. Qui comparirà l'attività di Anibeam.
activity-drawer-watched-one = Episodio { $episode } visto
activity-drawer-watched-run = Episodi da { $first } a { $last } visti
activity-drawer-watched-list = Episodi { $list } visti
activity-drawer-reached = Visto fino all'episodio { $episode }
activity-drawer-moved = Spostato in { $list }
activity-drawer-out = Episodio { $episode } uscito
activity-drawer-yesterday = Ieri
activity-drawer-log = Registro

## ActivityColumn

activity-column-episode-run = Episodi da { $first } a { $last }
activity-column-episode-list = Episodi { $list }
activity-column-downloads = { $count ->
    [one] { $count } download
   *[other] { $count } download
}
activity-column-batch = Download batch
activity-column-download = Download
activity-column-name-batch = { $title }, un batch
activity-column-name-episode = { $title }, episodio { $number }
activity-column-title = Attività
activity-column-down = giù
activity-column-up = su
activity-column-not-connected = { $client } non è collegato, quindi Anibeam non può mostrarne i download.
activity-column-connect-again = Ricollega
activity-column-downloading = In download ora
activity-column-fewer = Meno
activity-column-more = E altri { $count }
activity-column-nothing-downloading = Nessun download in corso.
activity-column-finished-today = Finiti oggi
activity-column-today = Oggi
activity-column-today-empty = Ricerche, download e nuove iscrizioni compaiono qui mentre succedono.
activity-column-stopping = Arresto
activity-column-starting = Avvio
activity-column-start-tip = Avvia il download
activity-column-stop-tip = Ferma il download; i dati scaricati restano
activity-column-cancelling = Annullamento
activity-column-cancel-all-tip = Annulla questi download
activity-column-cancel-tip = Annulla questo download
activity-column-size-of = { $got } di { $total }
activity-column-time-format = HH:mm
activity-column-left = { $time } rimasti
activity-column-waiting-peers = In attesa di peer
activity-column-episodes-done = { $count ->
    [one] { $done } di { $count } episodio fatto
   *[other] { $done } di { $count } episodi fatti
}
activity-column-cube-skipped = Episodio { $number }: saltato
activity-column-cube-done = Episodio { $number }: fatto
activity-column-cube-progress = Episodio { $number }: { $percent }%

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = Pronto
frame-strip-progress = { $doing }, { $done } di { $total }
frame-strip-idle = Niente in esecuzione
frame-strip-time-format = HH:mm
frame-finish-sign-in = Prima completa l'accesso a { $tracker }
frame-did-not-work = Non ha funzionato.
frame-could-not-open = Anibeam non è riuscito ad aprirlo. Copialo e aprilo tu.
frame-copy = Copia
frame-copied = Copiato
frame-status-refused = { $tracker } ha rifiutato l'aggiornamento
frame-status-refused-why = { $tracker } ha rifiutato l'aggiornamento: { $why }
frame-lists-refused = Impossibile spostare { $count ->
    [one] 1 serie
   *[other] { $count } serie
} su { $tracker }; vedi il registro attività
frame-lists-moved = { $count ->
    [one] 1 serie spostata
   *[other] { $count } serie spostate
} su { $tracker }
frame-notes-refused = { $tracker } non è riuscito a salvare le tue note
frame-notes-refused-why = { $tracker } non è riuscito a salvare le tue note: { $why }
frame-notes-saved = Note salvate
frame-connected = Collegato a { $tracker } come { $user }
frame-sign-in-stopped = L'accesso a { $tracker } si è fermato prima di finire.
frame-toast-hide-details = Nascondi dettagli
frame-toast-details = Dettagli
frame-toast-details-tip = Mostra cosa è andato storto, parola per parola, e copialo
frame-forward = Avanti
frame-copy-magnet = Copia magnet
frame-copy-link = Copia link torrent
frame-magnet-copied = Magnet copiato
frame-link-copied = Link copiato
frame-open-release-page = Apri pagina release
frame-open-folder = Apri cartella
frame-copy-path = Copia percorso
frame-path-copied = Percorso copiato
frame-mark-unwatched = Segna non visti da qui
frame-mark-watched = Segna visti fino a qui
frame-copy-title = Copia titolo
frame-open-on-anilist = Apri su AniList
frame-list-home-online = Cambialo su ogni lista collegata
frame-list-home-unmatched = Salvato su questo dispositivo: nessun tracker ha questa serie
frame-list-home-not-carried = Salvato su questo dispositivo: il tuo tracker non ha questa serie
frame-list-home-offline = Salvato su questo dispositivo finché non colleghi AniList o MyAnimeList
frame-moving-to = Spostamento in { $list }
frame-moved-to = Spostato in { $list }
frame-plan-added = Aggiunta di { $title } alla tua lista Da vedere
frame-plan-listed = { $title } è già nella tua lista
frame-delete-watched = { $kind ->
    [film] Elimina film visti
   *[episode] Elimina episodi visti
}
frame-delete-all = { $count ->
    [one] { $kind ->
        [film] Elimina il film
       *[episode] Elimina l'episodio
    }
   *[other] { $kind ->
        [film] Elimina tutti i { $count } film
       *[episode] Elimina tutti i { $count } episodi
    }
}
frame-delete-all-unfollow =
    { $count ->
        [one] Elimina e smetti di seguire
       *[other] Elimina tutto e smetti di seguire
    }
frame-series-gone = Quella serie non c'è più
frame-delete-none-watched = Nessun episodio visto di { $title } su disco
frame-delete-none = Niente di { $title } su disco
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] { $count ->
            [one] { $count } film visto
           *[other] { $count } film visti
        }
       *[episode] { $count ->
            [one] { $count } episodio visto
           *[other] { $count } episodi visti
        }
    }
   *[no] { $kind ->
        [film] { $count ->
            [one] { $count } film
           *[other] { $count } film
        }
       *[episode] { $count ->
            [one] { $count } episodio
           *[other] { $count } episodi
        }
    }
}
frame-delete-extras = { $count ->
    [one] { $count } extra
   *[other] { $count } extra
}
frame-delete-and = { $first } e { $second }
frame-join-comma = { $first }, { $second }
frame-delete-heading = Eliminare { $what } di { $title }?
frame-delete-base = I file e i loro sottotitoli verranno spostati nel cestino, da cui potrai recuperarli. I loro torrent verranno rimossi dal client torrent, così potrai scaricarli di nuovo.
frame-delete-confirm = Sposta nel cestino
frame-delete-unfollow-base =
    { $count ->
        [one] Anche l'iscrizione { $names } viene rimossa, così non si scaricano più nuovi episodi.
       *[other] Anche le iscrizioni { $names } vengono rimosse, così non si scaricano più nuovi episodi.
    }
frame-delete-unfollow-confirm = Elimina e smetti di seguire
frame-delete-downloading =
    { $kind ->
        [film] Il film è ancora in download. Quel download si ferma e il suo file incompleto viene eliminato.
       *[episode] { $count ->
                [one] L'episodio { $episodes } è ancora in download. Quel download si ferma e il suo file incompleto viene eliminato.
               *[other] Gli episodi { $episodes } sono ancora in download. Quei download si fermano e i loro file incompleti vengono eliminati.
            }
    }
frame-delete-done = { $what } di { $title } nel cestino
frame-delete-watched-done = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodi
}, { $size }, nel cestino
frame-delete-nothing = Niente da eliminare
frame-fix-not-drafted = Corretto, ma non è stato possibile preparare la segnalazione
frame-fix-agent = Corretto. { $agent } ci sta guardando, e la segnalazione si aprirà quando avrà finito
frame-fix-opening = Corretto. Apertura della segnalazione
frame-fix-not-saved = Impossibile salvare la correzione: { $error }
frame-fix-undone = { $count ->
    [one] { $count } file torna a essere letto dal nome
   *[other] { $count } file tornano a essere letti dal nome
}
frame-fix-done = { $count ->
    [one] Corretto come si legge { $count } file
   *[other] Corretto come si leggono { $count } file
}
frame-report-failed = Non è stato possibile preparare la segnalazione: { $error }
frame-report-untriaged = La segnalazione è aperta nel browser senza triage. { $error }
frame-report-open = La segnalazione è aperta nel browser, pronta da inviare
frame-downloads-not-read = Non letto.

## Main.qml
start-failed-title = La tua libreria non si è aperta
start-failed-locked = Anibeam non ha i permessi per scrivere nella sua cartella dati. Concedi il permesso e riprova.
start-failed-full = Il disco è pieno, libera un po' di spazio e riprova.
start-failed-unreadable = { -app-name } non ha potuto leggere la sua libreria; riprova o segnala la riga qui sotto.
start-failed-retry = Riprova
start-failed-quit = Esci
start-failed-copy = Copia

## HomePage

home-title = Home
home-ago-minutes = { $count } min fa
home-ago-hours = { $count } h fa
home-ago-days = { $count } g fa
home-today = Oggi
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = d MMM
home-day-date-format = ddd d MMM
home-time-format = HH:mm
home-day-time-format = ddd HH:mm
home-no-date-yet = Ancora senza data
home-unit-hours = h
home-unit-minutes = m
home-tile-season-span = S{ $season } { $span }
home-coming-up-title = In arrivo
home-coming-feed = Feed
home-coming-airing = In onda ora
home-recently-aired = Trasmessi di recente
home-recently-aired-when = { $ago }, { $when }
home-recently-aired-meta = { $episode }, { $count } da vedere
home-next-up-at = Prossimo, { $time }
home-unit-days-short = g
home-tile-estimated = stimato
home-tile-not-out = non ancora uscito
home-tile-downloading = in download
home-out-not-downloaded = Non ancora scaricato
home-continue = Continua
home-continue-fact = { $count } serie in corso
home-on-hold = In pausa
home-on-hold-fact = { $count } serie da riprendere
home-hero-open = Apri { $title }
home-hero-min-left = { $count } min rimasti
home-hero-previous = Serie precedente
home-hero-next = Serie successiva
home-card-episode = Ep. { $number }
home-card-episode-season = S{ $season } ep. { $number }
home-card-episode-titled = { $episode }, { $title }
home-added = Aggiunte di recente
home-added-fact = { $count } serie aggiunte nelle ultime 2 settimane
home-recommended = Consigliati per te
home-recommended-scope = Consigliati da
home-recommended-all = Tutti
home-recommended-in-library = In libreria
home-recommended-on-list = In lista
home-fresh = Inizia qualcosa di nuovo
home-fresh-fact = { $count } serie non iniziate
home-failed-title = La Home non si è caricata

## Onboarding

onboarding-language = Lingua
onboarding-step-welcome = Benvenuto
onboarding-step-library = La tua libreria
onboarding-step-lists = La tua lista
onboarding-step-downloads = Download
onboarding-step-ready = Pronto
onboarding-group-setup = Configurazione
onboarding-scan-reading = Lettura della cartella
onboarding-scan-found =
    { $count ->
        [one] Trovata { $count } serie
       *[other] Trovate { $count } serie
    }
onboarding-scan-starter-empty = Per ora la tua nuova cartella è vuota
onboarding-scan-no-video = Nessun file video trovato. Controlla di aver scelto la cartella giusta.
onboarding-scan-your-shows = le tue serie
onboarding-scan-looking-up = Ricerca di { $what }
onboarding-scan-looking-up-tally = Ricerca di { $what } in background, { $posters } di { $count } trovate
onboarding-scan-posters = Download delle locandine
onboarding-scan-posters-tally = Download delle locandine in background, { $posters } di { $count } trovate
onboarding-scan-seasons = Ricerca delle stagioni correlate
onboarding-scan-seasons-tally = Ricerca delle stagioni correlate in background, { $posters } di { $count } trovate
onboarding-choose-folder = Scegli la cartella degli anime
onboarding-step-later = Più tardi
onboarding-skip-setup = Salta configurazione
onboarding-title-welcome = Benvenuto in Anibeam
onboarding-title-library = Dove sono i tuoi anime?
onboarding-title-lists = Collega la tua lista di anime
onboarding-title-downloads = Come funzionano i download
onboarding-title-ready = È tutto pronto
onboarding-title-later = { $count ->
    [1] Pronto, 1 cosa per dopo
    [2] Pronto, 2 cose per dopo
    [3] Pronto, 3 cose per dopo
   *[other] Pronto, { $count } cose per dopo
}
onboarding-body-welcome = Anibeam tiene i tuoi anime in un solo posto. Trova le serie sul disco, le riproduce qui e tiene aggiornati AniList o MyAnimeList mentre guardi.
onboarding-body-library = Scegli la cartella in cui tieni le tue serie. Ogni sottocartella diventa una serie, con locandina, episodi e progressi di visione. Anibeam legge soltanto la cartella e non sposta né rinomina mai i file.
onboarding-body-lists = Accedi una volta e ogni episodio che finisci verrà segnato nella tua lista in automatico. L'accesso avviene nel browser, quindi Anibeam non vede mai la tua password.
onboarding-body-downloads = Segui una serie nella pagina Download e i nuovi episodi si scaricheranno nella tua libreria appena vanno in onda. Servono due cose: una fonte in cui cercare e un client torrent con cui scaricare.
onboarding-skip-step = Salta per ora
onboarding-get-started = Iniziamo
onboarding-open-app = Apri Anibeam
onboarding-continue = Continua
onboarding-payoff-library = La tua libreria
onboarding-payoff-plays = Lettore integrato
onboarding-payoff-list = La tua lista, sincronizzata
onboarding-payoff-episodes = Download automatici
onboarding-films-too = Funziona anche una cartella di film: chiamala Movies.
onboarding-choose-folder-button = Scegli cartella
onboarding-no-folder = Non ho ancora una cartella
onboarding-starter-where = Crea una cartella Anime in { $dir } e la aggiunge.
onboarding-add-another = Aggiungi un'altra cartella
onboarding-shelf-more = altre
onboarding-preview-show = La tua serie
onboarding-preview-finished = Episodio 3 finito qui
onboarding-preview-on-list = Nella tua lista: 3 visti
onboarding-search-title = Fonti di download
onboarding-search-tab-rss = Feed di ricerca RSS
onboarding-search-tab-list = Elenco di fonti
onboarding-search-rss-added = Aggiunto { $name } come feed di ricerca.
onboarding-search-terms-note = Termini: Anibeam non include fonti
onboarding-search-ready = { $count ->
    [one] { $count } fonte pronta per la ricerca.
   *[other] { $count } fonti pronte per la ricerca.
}
onboarding-pipe-source = Feed di fonti
onboarding-pipe-client-auto = Client integrato
onboarding-pipe-client-existing = Il tuo qBittorrent
onboarding-pipe-client-none = Solo libreria locale
onboarding-pipe-library = La tua libreria
onboarding-fetch-title = Client torrent
onboarding-fetch-auto = Ci pensa Anibeam
onboarding-fetch-recommended = Consigliato
onboarding-fetch-existing = Uso già qBittorrent
onboarding-fetch-none = Ho già i miei file
onboarding-ready-library = Libreria
onboarding-ready-library-series = { $count ->
    [one] { $count } cartella
   *[other] { $count } cartelle
}, { $series } serie finora
onboarding-ready-library-empty = { $count ->
    [one] { $count } cartella
   *[other] { $count } cartelle
}, vuota per ora
onboarding-ready-library-scanning = { $count ->
    [one] { $count } cartella
   *[other] { $count } cartelle
}, scansione in corso
onboarding-ready-lists = La tua lista
onboarding-ready-lists-as = { $tracker }, come { $user }
onboarding-ready-downloads = Download
onboarding-ready-downloads-sources = { $sources ->
    [0] Ancora nessuna fonte
    [one] { $sources } fonte
   *[other] { $sources } fonti
}
onboarding-ready-downloads-opens = Le impostazioni download si aprono subito dopo
onboarding-ready-set-up = Configura ora

## Rail.qml

rail-home = Home
rail-library = Libreria
rail-airing = In onda
rail-downloads = Download
rail-settings = Impostazioni
rail-downloads-complete =
    { $count ->
        [one] Download: { $count } iscrizione completata
       *[other] Download: { $count } iscrizioni completate
    }
rail-settings-note = Impostazioni: { $note }

## FixSheet.qml

fix-kind-episode = Episodio
fix-kind-opening = Opening
fix-kind-ending = Ending
fix-kind-preview = Anteprima
fix-kind-special = Speciale
fix-kind-other = Altro
fix-reads-season-episode = Stagione { $season } episodio { $number }
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name } non è riuscito ad avviare le correzioni. Premi Applica per riprovare.
fix-title = Correggi la lettura dei file
fix-rescan = Riscansiona cartella
fix-rescan-started = Rilettura della cartella
fix-filled-in = Compilato
fix-fill-in = Compila
fix-column-file = File
fix-column-reads-as = Letto come
fix-column-should-be = Dovrebbe essere
fix-fixed = Corretto
fix-number-placeholder = N.
fix-index-placeholder = Nessuno
fix-keep = Mantieni la correzione
fix-leave-as-read = Lascia il file come viene letto
fix-read-by-name = Leggi di nuovo il file dal nome
fix-report = Apri una segnalazione pubblica su GitHub
fix-close-unapplied =
    { $count ->
        [one] Chiudere senza applicare { $count } correzione?
       *[other] Chiudere senza applicare { $count } correzioni?
    }
fix-number-invalid = Prima correggi i numeri in rosso
fix-close-anyway = Chiudi comunque
fix-keep-editing = Continua a modificare
fix-apply-count =
    { $count ->
        [one] Applica { $count } correzione
       *[other] Applica { $count } correzioni
    }

## MatchPanel.qml

match-matched-to = Abbinata a { $title }
match-applied = Abbinamento applicato
match-found-tvmaze = Serie trovata su TVmaze
match-found-tmdb = Trovato su TMDB
match-found-anilist = Trovata su AniList
match-found-anilist-season = Trovata su AniList, stagione { $season }
match-found-mal = Trovata su MyAnimeList
match-sites-and = { $first } e { $next }
match-matched-on = Abbinata su { $sites }
match-provider-silent = { $provider } non ha risposto
match-title-walk = Abbina, { $walk }
match-title = Abbina
match-skip = Salta
match-refresh-info = Aggiorna info
match-refreshing = Aggiornamento di { $title }
match-clear-confirm = Rimuovi: elimina il legame e il numero di episodi impostato
match-clear = Rimuovi abbinamento
match-cleared = Abbinamento rimosso
match-search-placeholder = Cerca su { $provider }
match-link-tvmaze = Incolla un link di TVmaze o IMDb
match-link-tmdb = Incolla un link di TMDB o IMDb
match-link-anilist = Incolla un link di AniList o MyAnimeList
match-look-up = Cerca
match-searching = Ricerca su { $provider }
match-type-more = Scrivi almeno due lettere per cercare su { $provider }.
match-no-results = Nessun titolo trovato su { $provider }.
watching-on-disk = Su disco
watching-on-anilist = Su AniList
watching-not-in-library = Non in libreria
watching-anilist-updated = AniList aggiornato { $when }
watching-airing = In onda
watching-next-in = Prossimo: { $title } tra { $wait }
watching-episodes-waiting = Episodi in attesa
watching-up-to-date = In pari
watching-anilist-only = Solo su AniList
watching-summary-waiting =
    { $count ->
        [one] { $count } serie ha episodi in attesa.
       *[other] { $count } serie hanno episodi in attesa.
    }
watching-caught-up = Sei in pari.
watching-start-watching = Inizia a guardare
watching-play-next = Riproduci il prossimo
watching-open-on-anilist = Apri su AniList
watching-refreshing = Aggiornamento
watching-connect-title = AniList non è collegato
watching-connect-waiting = In attesa del browser
watching-connect-anilist = Collega AniList
watching-load-failed-title = La lista In visione non si è caricata
watching-planning-failed-title = La lista Da vedere non si è caricata
watching-empty-title = Niente nella lista In visione
watching-open-anilist = Apri AniList
watching-planning-on-disk = { $count } su disco

## LibraryPage.qml

library-hidden =
    { $count ->
        [one] { $count } serie nascosta
       *[other] { $count } serie nascoste
    }
library-hidden-sync-stops =
    { $count ->
        [one] { $count } serie nascosta, e la sua sincronizzazione con il tracker è in pausa
       *[other] { $count } serie nascoste, e la loro sincronizzazione con il tracker è in pausa
    }
library-unhidden =
    { $count ->
        [one] { $count } serie tornata, e di nuovo sincronizzata
       *[other] { $count } serie tornate, e di nuovo sincronizzate
    }
library-undo = Annulla
library-clearing-score =
    { $count ->
        [one] Cancellazione del voto di { $count } serie
       *[other] Cancellazione del voto di { $count } serie
    }
library-rating =
    { $count ->
        [one] Voto { $score } a { $count } serie
       *[other] Voto { $score } a { $count } serie
    }
library-moving =
    { $count ->
        [one] Spostamento di { $count } serie in { $list }
       *[other] Spostamento di { $count } serie in { $list }
    }
library-rescanning =
    { $count ->
        [one] Nuova scansione di { $count } serie
       *[other] Nuova scansione di { $count } serie
    }
library-finding-matches =
    { $count ->
        [one] Ricerca di un abbinamento per { $count } serie
       *[other] Ricerca di un abbinamento per { $count } serie
    }
library-sort-last-viewed = Visti di recente
library-sort-downloaded = Scaricati di recente
library-sort-title = Titolo
library-sort-progress = Progressi
library-sort-average-score = Voto medio
library-sort-my-score = Il mio voto
library-dir-a-to-z = Dalla A alla Z
library-dir-z-to-a = Dalla Z alla A
library-dir-oldest = Prima i più vecchi
library-dir-newest = Prima i più recenti
library-dir-least-watched = Prima i meno visti
library-dir-most-watched = Prima i più visti
library-dir-lowest = Prima i più bassi
library-dir-highest = Prima i più alti
library-group-none = Niente
library-group-season = Stagione
library-group-type = Tipo
library-group-genre = Genere
library-group-watch-state = Stato visione
library-empty-none = La tua libreria è vuota
library-empty-scanning = { $count ->
    [1] Cerco video nella tua cartella
   *[other] Cerco video nelle tue cartelle
}
library-empty-nothing = { $count ->
    [1] Ancora nessun video in questa cartella
   *[other] Ancora nessun video in queste cartelle
}
library-empty-missing = { $count ->
    [1] Questa cartella non c'è
   *[other] Queste cartelle non ci sono
}
library-empty-guide = Primi passi
library-empty-add-folder = Aggiungi cartella
library-empty-get = Trova qualcosa da guardare
library-empty-airing = Esplora in onda
library-empty-scan-again = Scansiona di nuovo
library-empty-settings = Impostazioni libreria
library-empty-pick-folder = Scegli una cartella per la libreria
library-tab-all = Tutto
library-tab-series = Serie
library-tab-movies = Film
library-tab-watched = Visti
library-tab-hidden = Nascosti
library-tab-on-my-list = Nella mia lista
library-tab-health = Stato della libreria
library-tab-stats = Statistiche
library-tab-fix-matches = Correggi abbinamenti
library-count-movies =
    { $count ->
        [one] { $count } film
       *[other] { $count } film
    }
library-count-watched = { $count } visti
library-count-hidden = { $count } nascosti
library-count-series =
    { $count ->
        [one] { $count } serie
       *[other] { $count } serie
    }
library-title = Libreria
library-all-genres = Tutti i generi
library-all-library = Tutta la libreria
library-search-placeholder = Cerca titoli o cartelle
library-sort = Ordina
library-group = Raggruppa
library-display = Visualizzazione
library-grid-style = Stile griglia
library-grid-compact = Compatta
library-grid-comfortable = Comoda
library-franchises-together = Franchise insieme
library-watched-shows = Serie viste
library-franchise-releases =
    { $count ->
        [one] 1 titolo
       *[other] { $count } titoli
    }
library-franchise-meta = Franchise
library-load-failed-title = La libreria non si è caricata
library-no-matches = Nessun risultato per "{ $query }"
library-none-in-genre =
    { $what ->
        [series] Nessuna serie { $genre } qui
        [films] Nessun film { $genre } qui
        [watched] Nessuna serie { $genre } vista qui
        [hidden] Nessuna serie { $genre } nascosta qui
       *[shows] Nessuna serie { $genre } qui
    }
library-none-here =
    { $what ->
        [series] Nessuna serie qui
        [films] Nessun film qui
        [watched] Nessuna serie vista qui
        [hidden] Nessuna serie nascosta qui
       *[shows] Nessuna serie qui
    }
library-clear-search = Cancella ricerca
library-show-all = Mostra tutto
library-picked = { $count } selezionati
library-pick-all = Tutti
library-pick-all-tip = Seleziona tutte le schede visibili (Ctrl+A)
library-unhide = Mostra
library-hide = Nascondi
library-rate = Vota
library-rate-tip = Applica un voto a ogni serie selezionata su tutti i tracker collegati
library-needs-tracker = Serve un tracker collegato e una serie abbinata
library-move-to-list = Sposta in lista
library-rescan = Riscansiona
library-find-match = Trova abbinamento
library-find-match-tip = Cerca un abbinamento per ogni selezione non abbinata
library-all-matched = Ogni serie selezionata ha già un abbinamento

## MetadataPage.qml

metadata-title = Info serie
metadata-filter-all = Tutte { $count }
metadata-filter-series = Serie { $count }
metadata-filter-films = Film { $count }
metadata-filter-missing = Tracciate in passato { $count }
metadata-scan-started = Scansione avviata
metadata-sort-added = Aggiunte
metadata-sort-season = Stagione
metadata-sort-a-to-z = A-Z
metadata-section-unmatched = Non riconosciute
metadata-section-missing = Tracciate in passato
metadata-section-incomplete = Episodi mancanti
metadata-section-empty = Non scaricate
metadata-section-airing = In onda
metadata-section-complete = Complete
metadata-no-info = Ancora nessuna info
metadata-state-aired = { $have } di { $aired } usciti
metadata-state-of = { $have } di { $expected }
metadata-state-of-extra = { $have } di { $expected } +{ $extra }
metadata-detail-none-aired = Nessuno dei { $aired } episodi usciti è su disco
metadata-detail-aired = { $have } di { $aired } usciti su disco
metadata-detail-aired-missing = { $have } di { $aired } usciti su disco, { $missing } mancanti
metadata-detail-none = Nessuno dei { $expected } episodi è su disco
metadata-detail-missing = { $have } di { $expected } su disco, { $missing } mancanti
metadata-walk-position = { $at } di { $total }
metadata-walk-done = Era l'ultima
metadata-walk-left =
    { $count ->
        [one] Ne resta 1 in Non riconosciute
       *[other] Ne restano { $count } in Non riconosciute
    }
metadata-next-in = Prossimo tra { $wait }
metadata-files-of = { $have } di { $expected }
metadata-files-on-disk = File su disco
metadata-forgot = { $title } dimenticata
metadata-refreshed-failed = { $refreshed } aggiornate, { $failed } non aggiornate
metadata-refreshed =
    { $count ->
        [one] { $count } serie aggiornata
       *[other] { $count } serie aggiornate
    }
metadata-found =
    { $count ->
        [one] Trovata { $count } serie
       *[other] Trovate { $count } serie
    }
metadata-found-some-left =
    { $count ->
        [one] Trovata { $count } serie, { $unmatched } ancora non riconosciute
       *[other] Trovate { $count } serie, { $unmatched } ancora non riconosciute
    }
metadata-found-nothing = Nessuna novità trovata, { $unmatched } ancora non riconosciute
metadata-all-recognised = Ogni serie è riconosciuta
metadata-count =
    { $count ->
        [one] { $count } serie
       *[other] { $count } serie
    }
metadata-search-placeholder = Filtra titoli
metadata-find-rest = Trova le altre
metadata-find-rest-started = Ricerca delle cartelle che Anibeam non conosce ancora
metadata-find-rest-tip = Cerca ogni cartella non abbinata sui siti di metadati, nell'ordine impostato nelle Impostazioni
metadata-refresh-all = Aggiorna tutto
metadata-refresh-all-started = Aggiornamento delle info di ogni serie
metadata-refresh-all-tip = Scarica di nuovo i metadati di ogni serie riconosciuta
metadata-crawling = Ricerca dei legami del franchise
metadata-crawl-progress = { $done } di { $total }
metadata-load-failed-title = Info serie non si è caricata
metadata-empty-scanned-title = Ancora niente nelle tue cartelle
metadata-no-matches = Nessun risultato per "{ $query }"
metadata-nothing-under =
    { $filter ->
        [Series] Niente in Serie
        [Movies] Niente in Film
        [MissingFiles] Niente in Mancanti
       *[other] Niente in { $filter }
    }
metadata-scan-all = Scansiona tutto
metadata-add-folder = Aggiungi cartella
metadata-clear-search = Cancella ricerca
metadata-show-all = Mostra tutto
metadata-refreshing = Aggiornamento di { $title }
metadata-refresh-tip = Scarica di nuovo le info di questa serie
metadata-forget-armed = Rimuovila
metadata-forget-confirm-tip = Clicca di nuovo per rimuovere questa serie e la sua cronologia da Anibeam
metadata-forget-tip = La cartella non è più sul disco: rimuovi questa serie e la sua cronologia da Anibeam

## AiringPage.qml

airing-title = In onda ora
airing-sort-popular = Popolarità
airing-sort-score = Voto
airing-sort-trending = Tendenza
airing-sort-favourites = Preferiti
airing-sort-soonest = Prossimo episodio
airing-sort-aired = Episodi usciti
airing-sort-episodes = Numero di episodi
airing-sort-start = Data di inizio
airing-sort-duration = Durata episodio
airing-sort-title = Titolo
airing-dir-most-popular = Prima i più popolari
airing-dir-least-popular = Prima i meno popolari
airing-dir-lowest = Prima i più bassi
airing-dir-highest = Prima i più alti
airing-dir-least-trending = Prima i meno di tendenza
airing-dir-most-trending = Prima i più di tendenza
airing-dir-fewest = Prima i meno
airing-dir-most = Prima i più
airing-dir-soonest = Prima i più vicini
airing-dir-latest = Prima i più lontani
airing-dir-oldest = Prima i più vecchi
airing-dir-newest = Prima i più recenti
airing-dir-shortest = Prima i più corti
airing-dir-longest = Prima i più lunghi
airing-dir-a-to-z = Dalla A alla Z
airing-dir-z-to-a = Dalla Z alla A
airing-season =
    { $season ->
        [Winter] Inverno { $year }
        [Spring] Primavera { $year }
        [Summer] Estate { $year }
        [Fall] Autunno { $year }
       *[other] { $season } { $year }
    }
airing-ago-minutes = { $minutes } min fa
airing-ago-hours = { $hours } h fa
airing-ago-days = { $days } g fa
airing-episode-out = { $episode } uscito { $ago }
airing-no-date = Ancora senza data
airing-in-library = In libreria
airing-out-today =
    { $count ->
        [one] { $count } episodio uscito oggi
       *[other] { $count } episodi usciti oggi
    }
airing-dismissed-one = { $title } non comparirà più qui
airing-dismissed =
    { $count ->
        [one] { $count } serie non comparirà più qui
       *[other] { $count } serie non compariranno più qui
    }
airing-planned-already-one = { $title } è già nella tua lista
airing-planned-already-all = Sono già tutte nella tua lista
airing-planned =
    { $count ->
        [one] Aggiunta di { $count } serie alla tua lista Da vedere
       *[other] Aggiunta di { $count } serie alla tua lista Da vedere
    }
airing-planned-some-already =
    { $count ->
        [one] Aggiunta di { $count } serie alla tua lista Da vedere ({ $already } già presenti)
       *[other] Aggiunta di { $count } serie alla tua lista Da vedere ({ $already } già presenti)
    }
airing-play-next = Riproduci il prossimo
airing-plan-to-watch = Da vedere
airing-get-more-episodes = Scarica altri episodi
airing-get-episodes = Scarica episodi
airing-open-on-anilist = Apri su AniList
airing-not-interested = Non mi interessa
airing-not-interested-count = { $count } non interessanti
airing-not-interested-tip = Le serie che hai segnato come non interessanti, nelle Impostazioni
airing-refreshing = Aggiornamento
airing-pick-season = Scegli un'altra stagione
airing-filter-all = Tutto
airing-filter-lists = Nelle mie liste
airing-filter-library = Nella mia libreria
airing-hide-lists = Nascondi le mie liste
airing-hide-lists-tip = Escludi le serie nelle tue liste di AniList o MAL
airing-hide-library = Nascondi la mia libreria
airing-hide-library-tip = Escludi le serie di cui hai episodi
airing-out-now = Usciti ora
airing-out-last-day =
    { $count ->
        [one] { $count } episodio nelle ultime 24 ore
       *[other] { $count } episodi nelle ultime 24 ore
    }
airing-out-fewer = Meno
airing-out-all = Tutti { $count }
airing-sort = Ordina
airing-load-failed-title = Impossibile raggiungere AniList
airing-reading-title = Caricamento delle serie in onda
airing-nothing-now = Niente in onda ora
airing-nothing-for = Niente in onda per { $season }
airing-nothing-read = Ancora niente caricato
airing-hides-empty-title = Qui è tutto nascosto dai tuoi filtri
airing-lists-empty-title = Niente qui è nelle tue liste
airing-library-empty-title = Niente qui è nella tua libreria
airing-show-everything = Mostra tutto
airing-picked = { $count } selezionate
airing-undo = Annulla
airing-season-name =
    { $season ->
        [Winter] Inverno
        [Spring] Primavera
        [Summer] Estate
        [Fall] Autunno
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = ddd d MMM, HH:mm
episode-row-date-upcoming-format = ddd d MMM
episode-row-date-format = d MMM yyyy
episode-row-mark-unwatched-tip = { $state }. Clicca per segnare non visti da qui
episode-row-mark-watched-tip = { $state }. Clicca per segnare visti fino a qui
episode-row-next-up = Prossimo
episode-row-versions =
    { $count ->
        [one] { $count } versione
       *[other] { $count } versioni
    }
episode-row-versions-tip =
    { $count ->
        [one] Lo stesso episodio da { $count } release. Clicca per scegliere quale riprodurre
       *[other] Lo stesso episodio da { $count } release. Clicca per scegliere quale riprodurre
    }
episode-row-downloading = Download { $percent }%
episode-row-get = Scarica episodio
episode-row-predicted = Previsto
episode-row-extra = Extra
episode-row-resume = Riprendi da { $time }

## EpisodeCubes.qml

episode-cubes-one = Un episodio
episode-cubes-range =
    { $count ->
        [one] { $count } episodio, da { $first } a { $last }
       *[other] { $count } episodi, da { $first } a { $last }
    }
episode-cubes-tip = Episodio { $number }: { $state }

## EpisodesPane.qml

episodes-pane-extras =
    { $count ->
        [one] { $count } extra
       *[other] { $count } extra
    }
episodes-pane-unmatched =
    { $count ->
        [one] { $count } file non abbinato
       *[other] { $count } file non abbinati
    }
episodes-pane-on-disk = Su disco
episodes-pane-not-on-disk = Non su disco
episodes-pane-season = S{ $season }
episodes-pane-get-tip = Scarica episodio { $number }
episodes-pane-none-on-disk = Nessun episodio su disco
episodes-pane-get-episodes = Scarica episodi
episodes-pane-change-match = Cambia abbinamento
episodes-pane-refreshing = Aggiornamento di { $title }

## ShowDetail.qml

show-detail-not-in-library = Questa cartella non è ancora nella libreria. Quando una scansione la trova, qui compaiono la sua locandina e i suoi episodi.
show-detail-film-on-disk = Il film è su disco.
show-detail-film-not-on-disk = Il film non è ancora su disco.
show-detail-complete-line = Andata in onda per intero, e tutti i { $total } episodi sono qui. Non arriverà altro, quindi l'iscrizione non ha più niente da fare.
show-detail-finished = Conclusa.
show-detail-airing = In onda.
show-detail-have-of-total = { $have } di { $total } episodi qui.
show-detail-have =
    { $count ->
        [one] { $count } episodio qui.
       *[other] { $count } episodi qui.
    }
show-detail-next-predicted =
    { $count ->
        [one] { $span } è previsto tra { $wait }.
       *[other] { $span } sono previsti tra { $wait }.
    }
show-detail-next-airs =
    { $count ->
        [one] { $span } va in onda tra { $wait }.
       *[other] { $span } vanno in onda tra { $wait }.
    }
show-detail-missing =
    { $count ->
        [one] L'episodio { $list } non è qui.
       *[other] Gli episodi { $list } non sono qui.
    }
show-detail-missing-more = Gli episodi { $list } e altri { $more } non sono qui.
show-detail-downloaded = Scaricato
show-detail-downloading = Download { $percent }%
show-detail-taken-adding = Preso dalla regola, in aggiunta
show-detail-taken = Preso dalla regola
show-detail-left-out = Escluso dalla regola
show-detail-subscribed-reading = Iscritto. qBittorrent sta leggendo il feed.
show-detail-taken-moving = La regola prende { $taken } { $releases ->
        [one] della { $releases } release
       *[other] delle { $releases } release
    } del feed; { $moving ->
        [one] { $moving } è
       *[other] { $moving } sono
    } in download qui sotto.
show-detail-taken-held = La regola prende { $taken } { $releases ->
        [one] della { $releases } release
       *[other] delle { $releases } release
    } del feed; { $torrents ->
        [one] { $torrents } torrent è
       *[other] { $torrents } torrent sono
    } nel client.
show-detail-taken-adding-line = La regola prende { $taken } { $releases ->
        [one] della { $releases } release
       *[other] delle { $releases } release
    } del feed; qBittorrent { $taken ->
        [one] la sta aggiungendo.
       *[other] le sta aggiungendo.
    }
show-detail-feed-holds-nothing = Il feed non ha ancora release. Quelle corrispondenti si scaricheranno da sole appena compaiono.
show-detail-nothing-fits = Niente nel feed corrisponde ancora alla regola. Le release corrispondenti si scaricheranno da sole appena compaiono.
show-detail-complete = Completa
show-detail-open-in-library = Apri in libreria
show-detail-feed-finds-nothing = Questo feed non trova nulla
show-detail-feed-empty-query = Cerca “{ $query }” su { $source }, che non ha dato risultati, quindi niente di nuovo può corrispondere alla regola. Di solito una ricerca più corta dà risultati; le parole tolte possono restare nella regola.
show-detail-feed-empty = Cerca su { $source }, che non ha dato risultati, quindi niente di nuovo può corrispondere alla regola. Di solito una ricerca più corta dà risultati; le parole tolte possono restare nella regola.
show-detail-feed-empty-earlier = qBittorrent mostra ancora quello che ha trovato una versione precedente di questo feed.
show-detail-repairing = Riparazione
show-detail-repair = Ripara
show-detail-unsubscribe = Annulla iscrizione
show-detail-remove-torrents =
    { $count ->
        [one] Rimuovi il torrent
       *[other] Rimuovi { $count } torrent
    }
show-detail-searches = Ricerche
show-detail-quoted = “{ $words }”
show-detail-whole-feed = tutto il feed
show-detail-from = Da
show-detail-rule = Regola
show-detail-rule-unfollowable = Impossibile scaricare nuovi episodi: la sua fonte risponde alle ricerche ma non ha un feed
show-detail-rule-active = Attiva
show-detail-keeps = Tiene
show-detail-keeps-value = release con “{ $words }”
show-detail-drops = Scarta
show-detail-drops-value = release con { $words }
show-detail-or = { $first } o { $second }
show-detail-last-took = Ultima presa
show-detail-saves-to = Salva in
show-detail-folder = Cartella
show-detail-in-the-feed = Nel feed
show-detail-feed-reading = Lettura del feed.
show-detail-feed-is-empty = Il feed è vuoto.
show-detail-read-again = Rileggi
show-detail-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeder
    }
show-detail-download = Scarica
show-detail-torrents = Torrent
show-detail-torrents-waiting = In attesa che qBittorrent aggiunga quello che prende la regola.
show-detail-torrents-none = Nessun torrent nel client per questa cartella.
show-detail-episode-code = S{ $season }E{ $number }
show-detail-source-host = { $source } ({ $host })

## SeriesPage.qml

series-trackers-both = { $first } e { $second }
series-count-cleared = Numero di episodi cancellato
series-count-set = Impostato a { $count } episodi
series-held-one-undated = Episodio { $first } ancora senza data
series-held-range-undated = Episodi da { $first } a { $last } ancora senza data
series-held-one-due = Episodio { $first } previsto per { $when }
series-held-range-due = Episodi da { $first } a { $last } previsti per { $when }
series-held-month-format = MMMM yyyy
series-fix-schedule = Episodi e date
series-fix-files = File
series-fix-rescan-folder = Riscansiona cartella
series-fix-match = Abbina
series-find-match = Trova abbinamento
series-rescan-show = Riscansiona serie
series-open-in-show-info = Apri in Info serie
series-delete-done =
    { $kind ->
        [film] { $count ->
            [one] { $count } film spostato nel cestino
           *[other] { $count } film spostati nel cestino
        }
        [episode] { $count ->
            [one] { $count } episodio spostato nel cestino
           *[other] { $count } episodi spostati nel cestino
        }
       *[file] { $count ->
            [one] { $count } file spostato nel cestino
           *[other] { $count } file spostati nel cestino
        }
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] { $count ->
            [one] { $count } film spostato nel cestino su { $device }
           *[other] { $count } film spostati nel cestino su { $device }
        }
        [episode] { $count ->
            [one] { $count } episodio spostato nel cestino su { $device }
           *[other] { $count } episodi spostati nel cestino su { $device }
        }
       *[file] { $count ->
            [one] { $count } file spostato nel cestino su { $device }
           *[other] { $count } file spostati nel cestino su { $device }
        }
    }
series-delete-picked =
    { $kind ->
        [film] { $count ->
            [one] { $count } film selezionato.
           *[other] { $count } film selezionati.
        }
        [episode] { $count ->
            [one] { $count } episodio selezionato.
           *[other] { $count } episodi selezionati.
        }
       *[file] { $count ->
            [one] { $count } file selezionato.
           *[other] { $count } file selezionati.
        }
    }
series-delete-move-picked =
    { $kind ->
        [film] { $count ->
            [one] Sposta { $count } film nel cestino
           *[other] Sposta { $count } film nel cestino
        }
        [episode] { $count ->
            [one] Sposta { $count } episodio nel cestino
           *[other] Sposta { $count } episodi nel cestino
        }
       *[file] { $count ->
            [one] Sposta { $count } file nel cestino
           *[other] Sposta { $count } file nel cestino
        }
    }
series-delete-move-picked-on =
    { $kind ->
        [film] { $count ->
            [one] Sposta { $count } film nel cestino su { $device }
           *[other] Sposta { $count } film nel cestino su { $device }
        }
        [episode] { $count ->
            [one] Sposta { $count } episodio nel cestino su { $device }
           *[other] Sposta { $count } episodi nel cestino su { $device }
        }
       *[file] { $count ->
            [one] Sposta { $count } file nel cestino su { $device }
           *[other] Sposta { $count } file nel cestino su { $device }
        }
    }
series-delete-click = Clicca i file da eliminare.
series-delete-move = Sposta nel cestino
series-delete-move-on = Sposta nel cestino su { $device }
series-pick-none = Deseleziona tutto
series-pick-all = Seleziona tutto
series-rescan-started = Scansione avviata
series-rated = Voto { $score }
series-rated-cleared = Voto rimosso
series-score-not-saved = Impossibile salvare il voto.
series-still-downloading-plays = { $episode } è ancora in download. Partirà appena il download sarà finito.
series-open-downloads = Apri Download
series-format-series = Serie
series-tracker-refused = { $tracker } ha rifiutato l'aggiornamento
series-tracker-refused-why = { $tracker } ha rifiutato l'aggiornamento: { $why }
series-tracker-check-accounts = { $list }. Controlla la connessione in Impostazioni > Account.
series-watched-up-to = Visti fino a { $episode }
series-unwatched-from = Non visti da { $episode }
series-undo = Annulla
series-play-downloading = Download dell'episodio { $number }
series-play-downloading-unnumbered = Download dell'episodio
series-play-continue = Continua
series-play-again = Guarda di nuovo
series-play-continue-episode = Continua ep. { $number }
series-play-next-season = Continua con la prossima stagione
series-play-again-from = Guarda di nuovo dall'ep. { $number }
series-play-episode = Riproduci ep. { $number }
series-stop-rewatching = Smetti di rivederlo
series-page-not-tracked = Non tracciata
series-not-tracked-on-disk =
    { $count ->
        [one] Non tracciata, { $count } episodio su disco
       *[other] Non tracciata, { $count } episodi su disco
    }
series-watched = { $count } visti
series-watched-of = { $watched } di { $total } visti
series-watched-of-estimate = { $watched } di { $total }+ visti
series-facts-episodes-estimate =
    { $count ->
        [one] { $count } episodio+
       *[other] { $count } episodi+
    }
series-facts-each = { $runtime } l'uno
series-facts-on-disk = { $count } su disco
series-facts-details = Dettagli
series-facts-hide-details = Nascondi dettagli
series-next = Prossimo: { $episode }
series-episodes-downloading =
    { $count ->
        [one] { $count } episodio in download
       *[other] { $count } episodi in download
    }
series-all-watched = Tutti visti
series-no-poster = Nessuna locandina
series-next-season-span = S{ $season } { $span }
series-next-predicted = { $span } previsto per { $date }, tra { $wait }
series-next-date-format = ddd d MMM
series-next-airs =
    { $count ->
        [one] { $span } va in onda tra { $wait }
       *[other] { $span } vanno in onda tra { $wait }
    }
series-downloading-episodes =
    { $count ->
        [one] Download di { $count } episodio
       *[other] Download di { $count } episodi
    }
series-downloading-film = In download
series-count-season-ends = La stagione { $season } finisce all'episodio { $number }
series-count-ends = Finisce all'episodio { $number }
series-count-gave-way = Avevi impostato { $count } episodi; non vale più
series-count-set-by-you = { $line }, impostato da te
series-change = Cambia
series-get-episodes = Scarica episodi
series-your-score = Il tuo voto { $score }
series-rate = Vota
series-page-average-score = Voto medio { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = { $votes } voti
series-page-mal = MyAnimeList { $score }
series-add-to-list = Aggiungi a una lista
series-page-rewatched =
    { $count ->
        [one] Rivista { $count } volta
       *[other] Rivista { $count } volte
    }
series-your-notes = Le tue note
series-studio = Studio
series-open-anilist = Apri su AniList
series-open-mal = Apri su MyAnimeList
series-add-notes = Aggiungi note
series-unhide = Mostra
series-show-title-text = Mostra il titolo come testo
series-show-logo = Mostra il logo
series-hide = Nascondi
series-hidden-toast = { $title } è nascosta qui, e Anibeam smette di sincronizzarla con AniList e MyAnimeList
series-unhidden-toast = { $title } è tornata, e si sincronizza di nuovo
series-quick-fix = Correzione rapida
series-film = Film
series-film-watched = Visto
series-film-not-started = Non ancora visto
series-film-mark-watched = Segna come visto
series-film-mark-unwatched = Segna come non visto
series-episodes = Episodi
series-extras = Opening, ending e altro
series-extras-openings = Opening
series-extras-endings = Ending
series-extras-previews = Anteprime e trailer
series-extras-specials = Speciali
series-extras-other = Altro
series-extras-group = { $kind }, { $count }
series-extra-files = File in più
series-synopsis = Trama
series-other-titles = Altri titoli
series-less = Meno
series-more = Altro
series-match = Abbina
series-naming-title = Nomi che funzionano
series-fix-how-files-read = Correggi la lettura dei file
series-characters = Personaggi
series-related-filling = Ancora in caricamento da AniList.
series-stills-hide = Nascondi miniature
series-stills-show = Mostra miniature
series-tab-seasons = Stagioni e correlati
series-seasons = Stagioni
series-relations = Correlati
series-seasons-here = Sei qui
series-relations-joins = Collegato a { $title }
series-seasons-none = Nessuna stagione o titolo correlato su AniList
series-tags = Tag
series-hide-spoilers = Nascondi spoiler
series-spoilers = Spoiler
series-all-tags = Tutti i tag
series-tag = { $name }, { $rank }%
series-recommendations = Consigliate
series-relation-owned = Nella tua libreria
series-relation-unreleased = Non ancora uscita
series-relation-on-anilist = Su AniList
series-score-saved = Voto salvato
series-score-cleared = Voto cancellato

## GetShow.qml

get-show-the-client = il client torrent
get-show-group-batch = Batch di { $group }
get-show-run = da { $first } a { $last }
get-show-episodes =
    { $count ->
        [one] Episodio { $list }
       *[other] Episodi { $list }
    }
get-show-episodes-inline =
    { $count ->
        [one] l'episodio { $list }
       *[other] gli episodi { $list }
    }
get-show-sending-to = Invio a { $client }
get-show-go =
    { $count ->
        [one] Scarica { $count } episodio
       *[other] Scarica { $count } episodi
    }
get-show-go-replace =
    { $count ->
        [one] Scarica { $count } episodio e sostituisci
       *[other] Scarica { $count } episodi e sostituisci
    }
get-show-go-subscribe =
    { $count ->
        [one] Scarica { $count } episodio e iscriviti
       *[other] Scarica { $count } episodi e iscriviti
    }
get-show-go-replace-subscribe =
    { $count ->
        [one] Scarica { $count } episodio, sostituisci e iscriviti
       *[other] Scarica { $count } episodi, sostituisci e iscriviti
    }
get-show-subscribe = Iscriviti ai nuovi episodi
get-show-nothing-new = Niente di nuovo da scaricare
get-show-pick-episode = Scegli un episodio
get-show-replace-off = Off. I file selezionati per { $episodes } vengono saltati perché sono già nella tua libreria. Attivalo per sostituirli.
get-show-replace-on = I file esistenti per { $episodes } verranno spostati nel cestino quando i nuovi download saranno finiti.
get-show-replace-on-the-way =
    { $count ->
        [one] { $episodes } è in download ora: quel download verrà annullato e i suoi file parziali spostati nel cestino.
       *[other] { $episodes } sono in download ora: quei download verranno annullati e i loro file parziali spostati nel cestino.
    }
get-show-kind-on-demand = Si avvia quando serve a una ricerca
get-show-kind-rss-search = Ricerca RSS
get-show-kind-rss-feed = Feed RSS
get-show-kind-json-search = Ricerca JSON
get-show-kind-indexer-search = Ricerca indexer
get-show-ready = Pronta
get-show-running = Attiva
get-show-not-running = Non attiva
get-show-switched-off = Spenta
get-show-show-releases = Mostra le release
get-show-show-releases-on = Mostra le release su { $name }
get-show-try-again = Riprova
get-show-searching = Ricerca
get-show-searching-source = Ricerca su { $name }
get-show-searching-elapsed = { $label }, { $seconds } s
get-show-releases =
    { $count ->
        [one] { $count } release
       *[other] { $count } release
    }
get-show-releases-covered =
    { $count ->
        [one] { $count } release, { $cover } di { $total } episodi coperti
       *[other] { $count } release, { $cover } di { $total } episodi coperti
    }
get-show-on-your-list = Nella tua lista
get-show-plan-to-watch = Da vedere
get-show-on-your-list-tip = È nella tua lista
get-show-plan-to-watch-tip = Mettila nella tua lista Da vedere
get-show-open-series-tip = La pagina della serie: dettagli, episodi e riproduzione
get-show-about = Info sulla serie
get-show-about-tip = La pagina della serie: trama, titoli correlati e trailer
get-show-next-in = Episodio { $number } tra { $wait }
get-show-airing = In onda
get-show-finished = Conclusa
get-show-total-episodes = { $count } episodi
get-show-downloading-episodes =
    { $count ->
        [one] Download di { $count } episodio
       *[other] Download di { $count } episodi
    }
get-show-downloading-torrents =
    { $count ->
        [one] Download di { $count } torrent
       *[other] Download di { $count } torrent
    }
get-show-in-library = Nella tua libreria
get-show-not-in-library = Non nella tua libreria
get-show-downloading = In download
get-show-stop-all = Ferma tutto
get-show-start-all = Avvia tutto
get-show-stop-all-tip = Ferma ogni download di questa serie; quello che hanno scaricato resta
get-show-start-all-tip = Riavvia ogni download di questa serie
get-show-cancel-all = Annulla tutto
get-show-cancel-all-tip = Annulla ogni download di questa serie e sposta nel cestino quello che hanno scritto
get-show-sources = Fonti disponibili
get-show-check-again = Controlla di nuovo
get-show-check-again-tip = Chiede a ogni provider su richiesta se è attivo. Non avvia nulla.
get-show-search-source = Cerca su { $name }
get-show-release-list = Tutte le release in una lista
get-show-your-library = La tua libreria
get-show-library-on-disk = { $have } di { $total } su disco
get-show-library-downloading = { $count } in download
get-show-library-nothing = Ancora niente
get-show-row-batch = { $group }, batch
get-show-batch-unlisted = episodi non elencati, l'intera serie dal titolo, un torrent
get-show-nothing-new-picked = Niente di nuovo selezionato
get-show-nothing-picked = Niente selezionato
get-show-pick-provider = Scegli un provider
get-show-plan-line = { $episodes } da { $groups } su { $source }.
get-show-and = { $first } e { $second }
get-show-not-on-host = Non su { $device }
get-show-host-has =
    { $count ->
        [one] { $device } ha già { $episodes }.
       *[other] { $device } ha già { $episodes }.
    }
get-show-library-has =
    { $count ->
        [one] La tua libreria ha già { $episodes }.
       *[other] La tua libreria ha già { $episodes }.
    }
get-show-together = in tutto
get-show-torrents-unit =
    { $count ->
        [one] torrent
       *[other] torrent
    }
get-show-replace = Sostituisci gli episodi che hai già
get-show-sequential = Scarica in ordine
get-show-sequential-on = On: ogni nuovo torrent scarica i pezzi dall'inizio, così i primi episodi finiscono prima e puoi guardare mentre arriva il resto. Nel complesso un po' più lento.
get-show-sequential-off = Off: il client scarica i pezzi nell'ordine in cui li offre lo swarm.
get-show-rolling = Download progressivi
get-show-rolling-on = On: { $count } episodi si scaricano ora, e finirne uno avvia il successivo.
get-show-rolling-on-delete = On: { $count } episodi si scaricano ora, e finirne uno avvia il successivo. Gli episodi visti vengono eliminati in automatico.
get-show-rolling-off = Off: ogni episodio selezionato si scarica subito.
get-show-follow-off = Off: i nuovi episodi compaiono qui come mancanti, e niente si scarica in automatico.
get-show-follow-no-feed = { $source } non ha un feed da seguire, quindi i nuovi episodi non possono scaricarsi da lì in automatico.
get-show-follow-pick-group = Prima scegli un gruppo: un'iscrizione segue un gruppo e una qualità.
get-show-follow-batch-only = Qui { $group } ha solo un batch, quindi non c'è un feed di singoli episodi a cui iscriversi.
get-show-follow-on = On: un feed per { $feed } su { $source }. I nuovi episodi si scaricano in automatico appena compaiono.
get-show-confirm =
    { $count ->
        [one] { $episodes } è in download ora. Sostituirlo annullerà quel download e sposterà i suoi file parziali nel cestino.
       *[other] { $episodes } sono in download ora. Sostituirli annullerà quei download e sposterà i loro file parziali nel cestino.
    }
get-show-confirm-go = Annulla e sostituisci
get-show-state-error = Errore
get-show-state-files-missing = File mancanti
get-show-state-stopped = Fermato
get-show-state-waiting-peers = In attesa di peer
get-show-state-metadata = Download metadati
get-show-state-queued = In coda
get-show-state-checking = Controllo file
get-show-state-allocating = Allocazione
get-show-state-moving = Spostamento file
get-show-state-waiting = In attesa
get-show-a-batch = Un batch
get-show-no-group = Gruppo non nel nome
get-show-likely = probabilmente { $source }
get-show-tracker = tracker { $tracker }
get-show-not-known = Ancora sconosciuto
get-show-bytes-of = { $done } di { $size }
get-show-speed-down = { $speed }/s giù
get-show-time-left = { $wait } rimasti
get-show-stopping = Arresto
get-show-starting = Avvio
get-show-stop = Ferma
get-show-start-tip = Riavvia il download
get-show-stop-tip = Ferma il download; i dati scaricati restano
get-show-cancelling = Annullamento
get-show-cancel-tip = Annulla questo download e sposta nel cestino quello che ha scritto
get-show-episode-order = Scarica in ordine di episodio
get-show-episode-order-on = On: i pezzi arrivano dall'inizio di ogni file, così i primi episodi finiscono prima.
get-show-cube-skipped = Episodio { $number }: saltato
get-show-cube-done = Episodio { $number }: fatto
get-show-cube-percent = Episodio { $number }: { $percent }%
get-show-fact-torrent = Torrent
get-show-fact-release = Release
get-show-fact-from = Da
get-show-fact-saving-to = Salva in
get-show-span-counting = Conteggio
get-show-span-unknown = { $runs }?
get-show-span-episodes = Episodi { $runs }
get-show-cube-no-release = Episodio { $number }: nessuna release da { $group }
get-show-seeders = { $count } seeder
get-show-cube-on-disk = già su disco, clicca per sostituirlo
get-show-cube-downloading = in download ora, clicca per sostituirlo
get-show-extra-complete-series = Serie completa
get-show-extra-multi-season = Più stagioni
get-show-extra-ova = OVA
get-show-extra-ovas = OVA
get-show-extra-specials = Speciali
get-show-extra-movie = Film
get-show-extra-movies = Film
get-show-extra-extras = Extra
get-show-extra-ep = Ep. { $runs }
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +altri
get-show-other-zero = { $title } 0
get-show-span-note-plus = + { $items }
get-show-extra-count =
    { $count ->
        [one] + { $count } extra
       *[other] + { $count } extra
    }
get-show-extra-videos =
    { $count ->
        [one] { $count } video
       *[other] { $count } video
    }
get-show-extra-episodes-more = { $episodes } + altri
get-show-batch-counting-short = conteggio…
get-show-plan-also = Anche in questo torrent
get-show-plan-different-show = Altra serie
get-show-plan-whole-torrent = tutto il torrent
get-show-plan-videos-unit =
    { $count ->
        [one] video
       *[other] video
    }
get-show-plan-other-summary = Questo torrent è per { $other }, non per { $show }.
get-show-plan-other-fallback = questa serie
get-show-plan-complete-with = Serie completa con { $items }.
get-show-plan-complete-only = Pacchetto serie completa.
get-show-plan-includes = Include { $items }.
get-show-plan-items = { $items }.
get-show-plan-extra-beyond =
    { $count ->
        [one] { $count } video extra oltre a questi episodi.
       *[other] { $count } video extra oltre a questi episodi.
    }
get-show-go-other = Scarica { $title }
get-show-go-other-batch = Scarica il batch di { $title }
get-show-go-more-count = { $base } + altri { $count }
get-show-go-more = { $base } + altri

## TorrentRow

torrent-row-state-downloading = Download
torrent-row-state-stalled = Bloccato
torrent-row-state-metadata = Download metadati
torrent-row-state-queued = In coda
torrent-row-state-stopped = Fermato
torrent-row-state-done = Fatto
torrent-row-state-seeding = In seed
torrent-row-state-checking = Controllo
torrent-row-state-moving = Spostamento
torrent-row-state-error = Errore
torrent-row-state-files-missing = File mancanti
torrent-row-state-making-room = Libero spazio
torrent-row-state-finding-peers = Ricerca peer
torrent-row-state-waiting = In attesa
torrent-row-done-of-size = { $done } di { $size }
torrent-row-speed-down = { $speed }/s giù
torrent-row-speed-up = { $speed }/s su
torrent-row-time-left = { $time } rimasti
torrent-row-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeder
    }
torrent-row-rolling = progressivo, episodi da { $next } a { $through } di { $total }
torrent-row-stop = Ferma
torrent-row-seed = Seed

## SourceRow

source-row-counts = { $count } serie
source-row-counts-movies =
    { $movies ->
        [one] { $count } serie, { $movies } cartella di film
       *[other] { $count } serie, { $movies } cartelle di film
    }
source-row-unavailable = Non disponibile
    .tip = Anibeam non raggiunge questa cartella. Se è su un disco non collegato o non montato, collegalo e Anibeam la ritrova. Se è stata spostata, rimuovila qui e aggiungi la nuova posizione.
source-row-rescan = Riscansiona
source-row-remove-question = Rimuovere { $name }, { $count } serie e la loro cronologia?

## StartSourceSheet

start-source-title = Avviare { $service } per { $name }?
start-source-busy = Avvio di { $service }. { $name } si accende quando risponde; può volerci fino a un minuto.
start-source-body = { $service } è il servizio che cerca su { $name } per Anibeam. Avviarlo lo fa girare in background su questo computer, e continua a girare dopo la chiusura di Anibeam.
start-source-starting = Avvio

## SearchProgress

search-progress-why-slow = { $endpoint } è lento a rispondere in questo momento.
search-progress-searching = Ricerca
search-progress-seconds = { $seconds } s
search-progress-try = Prova { $endpoint }

## ReleaseTable

release-table-col-release = Release
release-table-col-group = Gruppo
release-table-col-res = Ris.
release-table-col-rip = Rip
release-table-col-ep = Ep
release-table-col-size = Dim.
release-table-col-seeders = Seeder
release-table-col-leechers = Leecher
release-table-col-downloads = Download
release-table-col-released = Uscita
release-table-tick-all = Seleziona tutte le release
release-table-untick-all = Deseleziona tutte le release
release-table-on-disk = Su disco
release-table-other-on-disk = Altra release su disco
release-table-season-batch = Batch stagione { $season }
release-table-batch = Batch
release-table-via = via { $source }
release-table-season-episode = S{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = d MMMM yyyy, HH:mm
release-table-download = Scarica
release-table-more = e altre { $count }. Restringi la lista o ordinala per vedere prima le altre.
release-table-pick = Scegli questa release

## DownloadsPage

downloads-title = Download
downloads-builtin-client = Client integrato
downloads-start-done = { $name } è attiva e accesa
downloads-disk-film = Film
downloads-disk-watched = { $size } visti
downloads-disk-all-watched = tutto visto
downloads-delete-watched-menu =
    { $count ->
        [one] Ogni episodio visto: { $count } episodio, { $size }
       *[other] Ogni episodio visto: { $count } episodi, { $size }
    }
downloads-delete-finished-menu =
    { $count ->
        [one] Ogni serie conclusa che hai visto: { $count } serie, { $size }
       *[other] Ogni serie conclusa che hai visto: { $count } serie, { $size }
    }
downloads-titles-and = { $list } e { $last }
downloads-titles-more = { $list } e altre { $count }
downloads-delete-finished-none = Nessuna serie conclusa è stata vista per intero
downloads-delete-watched-none = Niente di visto è su disco
downloads-delete-finished-heading =
    { $count ->
        [one] Eliminare { $count } serie conclusa, { $size }?
       *[other] Eliminare { $count } serie concluse, { $size }?
    }
downloads-delete-finished-base = { $titles }. Include solo le serie segnate come concluse con ogni episodio visto; quelle ancora in onda o non confermate restano. Tutti i loro file (extra compresi) verranno spostati nel cestino, e i loro torrent verranno rimossi da { $client }, così potrai scaricarli di nuovo.
downloads-delete-watched-heading =
    { $count ->
        [one] Eliminare { $count } episodio visto, { $size }?
       *[other] Eliminare { $count } episodi visti, { $size }?
    }
downloads-delete-watched-base = Ogni episodio che hai visto, in tutte le serie. Gli episodi non visti e gli extra restano. File e sottotitoli verranno spostati nel cestino, da cui potrai recuperarli. I loro torrent verranno rimossi da { $client }, così potrai scaricarli di nuovo.
downloads-move-to-trash = Sposta nel cestino
downloads-remove-group-torrents =
    { $count ->
        [one] Rimuovi il torrent
       *[other] Rimuovi i suoi { $count } torrent
    }
downloads-run-span = da { $from } a { $to }
downloads-run-pair = { $first } e { $second }
downloads-gap-missing =
    { $count ->
        [one] Episodio { $runs } mancante
       *[other] Episodi { $runs } mancanti
    }
downloads-gap-not-downloaded =
    { $count ->
        [one] Episodio { $runs } non scaricato
       *[other] Episodi { $runs } non scaricati
    }
downloads-gap-then-not-downloaded = { $runs } non scaricati
downloads-trying-query = Provo { $query }
downloads-client-settings = Impostazioni client torrent
downloads-error-unknown = Qualcosa è andato storto. Riprova.
downloads-search-all-off = Tutte le fonti sono disattivate. Attivane una per cercare.
downloads-turn-on = Accendi { $name }
downloads-search-no-sources = Ancora nessuna fonte di ricerca. Aggiungi un elenco di fonti in Impostazioni > Download.
downloads-no-sources = Ancora nessuna fonte in cui cercare
downloads-search-none-started = Nessuna fonte è riuscita ad avviare la ricerca. Riprova tra un attimo.
downloads-auto-resolution = Ristretto a { $resolution }, la più alta disponibile
downloads-search-one-failed = La ricerca su { $name } non ha funzionato. Riprova, o cerca su un'altra fonte.
downloads-search-all-failed = Nessuna fonte è riuscita a cercare. Riprova tra un attimo.
downloads-narrowing-on = Restringo su { $name }
downloads-refine-zero = Non resterebbe niente, quindi la lista resta com'è.
downloads-refine-no-match = Nessuna release corrisponde a quel termine.
downloads-refine-empty = Scrivi un termine per restringere.
downloads-refine-no-change = Non cambierebbe nulla.
downloads-movie-tick-one = Seleziona una release, poi fai clic su Scarica come film.
downloads-group-downloading = In download
downloads-group-seeding = In seed
downloads-group-done = Fatti
downloads-group-stopped = Fermati
downloads-group-broken = File mancanti
downloads-sub-nofeed = Non seguibili
downloads-sub-complete = Complete
downloads-sub-airing = In onda
downloads-sub-incomplete = Incomplete
downloads-sub-missing = Non in libreria
downloads-torrents =
    { $count ->
        [one] { $count } torrent
       *[other] { $count } torrent
    }
downloads-rule-film-on-disk = Film, su disco
downloads-rule-all-here = Tutti i { $total } qui
downloads-rule-next =
    { $predicted ->
        [yes] Ep { $episode } previsto tra { $time }
       *[no] Ep { $episode } tra { $time }
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] Ep da { $episode } a { $through } previsti tra { $time }
       *[no] Ep da { $episode } a { $through } tra { $time }
    }
downloads-rule-have-of = { $have } di { $total } qui
downloads-rule-have =
    { $count ->
        [one] { $count } episodio qui
       *[other] { $count } episodi qui
    }
downloads-tag-not-downloaded = Non scaricato
downloads-tag-missing = { $count } mancanti
downloads-tag-n-not-downloaded = { $count } non scaricati
downloads-tag-unknown = Sconosciuto
downloads-speed-down = { $speed }/s giù
downloads-time-left = { $time } rimasti
downloads-repair-trying = Provo ricerche più corte
downloads-sent-to-client = { $title } inviato a { $client }
downloads-sent-to-client-adding = { $title } inviato a { $client }. Lo sta ancora aggiungendo.
downloads-files-torrents = quello che hanno scaricato i torrent
downloads-files-torrents-remote = quello che hanno scaricato i torrent, eliminato da { $client }
downloads-files-folder-and = { $folder } e { $torrents }
downloads-unsubscribe-heading = Annullare l'iscrizione a { $title }?
downloads-followed-times = Seguita { $count } volte
downloads-keep-one = Tienine una
downloads-keep-heading = Tieni una sola iscrizione per { $title }
downloads-keep-confirm =
    { $count ->
        [one] Rimuovi l'altra
       *[other] Rimuovi le altre { $count }
    }
downloads-unsubscribe-base = Il suo feed e la sua regola di download verranno rimossi da { $client }, quindi non si scaricheranno nuovi episodi.
downloads-unsubscribe-complete-heading = Annullare l'iscrizione a tutte le { $count } serie complete?
downloads-unsubscribe-complete-base = I loro feed e le loro regole di download verranno rimossi da { $client }. Tutti i loro episodi sono già nella tua libreria.
downloads-files-folders-and-torrents = le loro cartelle e quello che hanno scaricato i loro torrent
downloads-subscription-stays = { $base } L'iscrizione resta.
downloads-cancel-heading = Annullare { $title }?
downloads-cancel-group-base =
    { $count ->
        [one] Il suo download si fermerà e verrà rimosso da { $client }.
       *[other] I suoi { $count } download si fermeranno e verranno rimossi da { $client }.
    }
downloads-files-so-far-it = quello che ha scaricato finora
downloads-files-so-far-they = quello che hanno scaricato finora
downloads-cancel-download = Annulla il download
downloads-keep-downloading = Continua il download
downloads-remove-heading = Rimuovere { $title }?
downloads-remove-group-base =
    { $count ->
        [one] Il suo torrent verrà rimosso da { $client }; i file restano, a meno che tu non spunti la casella qui sotto.
       *[other] I suoi { $count } torrent verranno rimossi da { $client }; i file restano, a meno che tu non spunti la casella qui sotto.
    }
downloads-remove-detail-base =
    { $count ->
        [one] Il suo { $count } torrent verrà rimosso da { $client }; i file restano, a meno che tu non spunti la casella qui sotto.
       *[other] I suoi { $count } torrent verranno rimossi da { $client }; i file restano, a meno che tu non spunti la casella qui sotto.
    }
downloads-remove-broken-heading = Rimuovere i torrent di tutte le { $count } serie con file mancanti?
downloads-remove-broken-base = I loro { $count } torrent verranno rimossi da { $client }. Le loro cartelle mancano, quindi nessun file verrà toccato; le iscrizioni restano.
downloads-remove-torrent-heading = Rimuovere questo torrent?
downloads-files-it-downloaded = quello che ha scaricato
downloads-cancel-torrent-heading = Annullare questo download?
downloads-cancel-many-heading =
    { $count ->
        [one] Annullare { $count } download?
       *[other] Annullare { $count } download?
    }
downloads-cancel-many-base = Tutti i download di questa serie si fermeranno e verranno rimossi da { $client }.
downloads-cancel-many-finished = { $base } Anche quelli completati ({ $count }) verranno rimossi da { $client }, e i loro file restano.
downloads-cancel-all = Annullali tutti
downloads-summary-connecting = Connessione.
downloads-summary-client-on = { $client } { $version } è collegato.
downloads-summary-client-off = { $client } non è collegato. Controlla indirizzo e password in Impostazioni > Download.
downloads-summary-native = Anibeam cerca da solo nelle tue fonti.
downloads-summary-native-with = Anibeam cerca da solo nelle tue fonti. { $client }
downloads-subscribed-as = Iscritto come { $name }.
downloads-asked-to-subscribe = Chiesto a { $client } di iscriversi a { $name }. È ancora in configurazione.
downloads-repaired =
    { $count ->
        [one] { $name } riparata: il feed trova { $count } release
       *[other] { $name } riparata: il feed trova { $count } release
    }
downloads-repaired-keeps =
    { $count ->
        [one] { $name } riparata: il feed trova { $count } release e la regola tiene “{ $term }”
       *[other] { $name } riparata: il feed trova { $count } release e la regola tiene “{ $term }”
    }
downloads-sent-torrents =
    { $count ->
        [one] { $count } torrent inviato a { $client }.
       *[other] { $count } torrent inviati a { $client }.
    }
downloads-sent-torrents-adding =
    { $count ->
        [one] { $count } torrent inviato a { $client }. Lo sta ancora aggiungendo.
       *[other] { $count } torrent inviati a { $client }. Li sta ancora aggiungendo.
    }
downloads-added-torrents =
    { $count ->
        [one] { $count } torrent aggiunto.
       *[other] { $count } torrent aggiunti.
    }
downloads-trashed-paths =
    { $count ->
        [one] { $count } percorso di { $title } spostato nel cestino
       *[other] { $count } percorsi di { $title } spostati nel cestino
    }
downloads-show-gone = Quella serie non è più nella libreria
downloads-activity-hide = Nascondi attività
downloads-activity = Attività
downloads-moving =
    { $count ->
        [one] { $count } download attivo
       *[other] { $count } download attivi
    }
downloads-back = Torna ai Download
downloads-chip-search-ready = Ricerca pronta
downloads-chip-search-starting = Avvio ricerca
downloads-chip-search-off = Ricerca spenta
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } spento
downloads-chip-client-not-connected = { $client } non è collegato. Ricollega, o controlla il suo indirizzo nelle Impostazioni
downloads-chip-client-switch = Clicca per cambiare client
downloads-connecting = Connessione
downloads-reconnect = Ricollega
downloads-search-placeholder = Cerca una serie, o il nome di una release
downloads-search-go-tip = Cerca nomi di release su { $names }
downloads-search-go-off = Tutte le fonti sono disattivate.
downloads-suggest-airing =
    { $predicted ->
        [yes] In onda, episodio { $episode } previsto tra { $time }
       *[no] In onda, episodio { $episode } tra { $time }
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] In onda, episodi da { $episode } a { $through } previsti tra { $time }
       *[no] In onda, episodi da { $episode } a { $through } tra { $time }
    }
downloads-suggest-finished = Conclusa
downloads-suggest-in-library = Nella tua libreria
downloads-suggest-on-anilist = Su AniList, non nella tua libreria
downloads-plan-to-watch = Da vedere
downloads-suggest-release-search = Cerca invece nomi di release per “{ $query }” su { $names }
downloads-key-return = Invio
downloads-magnet-invalid = Questo link magnet non indica un torrent
downloads-magnet-film = Scarica come film
downloads-sources = Fonti
downloads-source-hint-starting = avvio
downloads-source-hint-down = non attiva
downloads-source-with-state = { $name }: { $state }
downloads-source-tip-down = { $name } richiede un servizio helper che non è attivo. Clicca per avviarlo.
downloads-source-tip-on = Le ricerche interrogano { $name }. Clicca per disattivarla.
downloads-source-tip-off = Disattivata. Clicca per interrogare di nuovo { $name }.
downloads-source-tip-url = { $tip } { $url }
downloads-check = Controlla
    .tip = Chiede se ogni fonte su richiesta è attiva. Non avvia nulla.
downloads-check-busy = Controllo
downloads-back-to-grid = Torna alla griglia
    .tip = Torna a { $title } e a quello che ha trovato ogni provider. Esc fa lo stesso.
downloads-releases-on =
    { $count ->
        [one] { $count } release su { $name }
       *[other] { $count } release su { $name }
    }
downloads-found-searching = ricerca
downloads-found-failed = non riuscita
downloads-found-cancelled = annullata
downloads-found-retry-tip =
    { $why }
    Clicca per riprovare
downloads-facet-groups = Gruppo
downloads-facet-quality = Qualità
downloads-facet-words = Parole
downloads-filters-fewer = Meno filtri
downloads-filters-more = Altri filtri ({ $count })
downloads-narrow-placeholder = Restringi con un termine, o -termine per escludere
downloads-best-match = Migliore
    .tip = Tiene le release simili alla migliore: { $query }
downloads-best-match-none = Nessuna release spicca qui
downloads-strip-have-of = { $have } di { $total } episodi su disco
downloads-strip-have =
    { $count ->
        [one] { $count } episodio su disco
       *[other] { $count } episodi su disco
    }
downloads-strip-next =
    { $predicted ->
        [yes] episodio { $episode } previsto tra { $time }
       *[no] episodio { $episode } tra { $time }
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] episodi da { $episode } a { $through } previsti tra { $time }
       *[no] episodi da { $episode } a { $through } tra { $time }
    }
downloads-strip-complete = completa
downloads-strip-line-more = { $disk }, { $more }.
downloads-sentence = { $text }.
downloads-strip-none-on-disk = Nessuna di queste release è per un episodio che hai già.
downloads-strip-on-disk =
    { $count ->
        [one] { $count } release qui è il file che hai, segnata Su disco
       *[other] { $count } release qui sono il file che hai, segnate Su disco
    }
downloads-strip-other-on-disk =
    { $count ->
        [one] { $count } release è per un episodio che hai da un'altra release
       *[other] { $count } release sono per un episodio che hai da un'altra release
    }
downloads-strip-both = { $first }; { $second }.
downloads-tick-missing =
    { $count ->
        [one] Seleziona { $count } episodio mancante
       *[other] Seleziona i { $count } episodi mancanti
    }
    .tip = Per ogni episodio mancante, seleziona la release con più seeder
downloads-open-in-library = Apri in libreria
downloads-not-this-show = Non è questa serie
downloads-no-releases = Nessuna release
downloads-try-source = Prova { $name }
downloads-ticked =
    { $count ->
        [one] { $count } release selezionata
       *[other] { $count } release selezionate
    }
downloads-nothing-ticked = Niente selezionato
downloads-ticked-size = { $size } in tutto.
downloads-tick-all = Seleziona tutto
downloads-working = Attendi
downloads-download-ticked =
    { $count ->
        [one] Scarica { $count } release
       *[other] Scarica { $count } release
    }
downloads-download-shown = Scarica le { $count } mostrate
downloads-download-all = Scarica tutte e { $count }
downloads-download-movie = Scarica come film
    .tip = Una release selezionata, salvata direttamente nella cartella dei film
downloads-subscribe = Iscriviti
downloads-name-placeholder = Preso dalla prima release
downloads-subscribe-search = Iscriviti a questa ricerca
downloads-subscribe-no-feed = Qui non c'è un feed a cui iscriversi
downloads-preview-again = Mostra di nuovo la regola
downloads-preview-show = Mostra la regola che crea
downloads-preview-from = Da { $host }
downloads-preview-from-named = Da { $host } ({ $name })
downloads-preview-must = Deve contenere { $terms }
downloads-preview-must-not = Non deve contenere { $terms }
downloads-lens-gaps-count = Mancanti in libreria  { $count }
downloads-lens-airing-count = In onda  { $count }
downloads-lens-following-count = Seguite  { $count }
downloads-lens-downloaded-count = Scaricate  { $count }
downloads-nothing-missing = Non manca niente
downloads-need-files =
    { $count ->
        [one] A { $count } download mancano i file
       *[other] A { $count } download mancano i file
    }
downloads-need-errors =
    { $count ->
        [one] { $count } download si è fermato per un errore
       *[other] { $count } download si sono fermati per un errore
    }
downloads-need-show = Mostra
downloads-lens-airing-none = Niente nella tua libreria è in onda
downloads-airing-now = In onda ora
downloads-lens-following = Seguite
downloads-card-next =
    { $predicted ->
        [yes] Episodio { $episode } previsto tra { $time }
       *[no] Episodio { $episode } tra { $time }
    }
downloads-card-next-span =
    { $predicted ->
        [yes] Episodi da { $episode } a { $through } previsti tra { $time }
       *[no] Episodi da { $episode } a { $through } tra { $time }
    }
downloads-rules-error = Anibeam non è riuscito a leggere le tue iscrizioni. Riprova tra un attimo.
downloads-removing-to-go = Rimozione, ne mancano { $count }
downloads-unsubscribe-all = Annulla tutte e { $count }
downloads-unsubscribe = Annulla iscrizione
downloads-no-rules = Nessuna iscrizione
downloads-search = Cerca
downloads-usage-watched = Visti
downloads-usage-not-watched = Non visti
downloads-deleting = Eliminazione
downloads-delete-watched = Elimina visti
downloads-delete-watched-frees = Elimina { $size } visti
downloads-remove-all = Rimuovi tutti e { $count }
downloads-on-disk = Su disco
downloads-nothing-downloaded = Niente di scaricato
downloads-client-off-title = { $client } non è collegato
downloads-connect-again = Ricollega
downloads-view-grid = Griglia
downloads-view-list = Lista
downloads-chip-subscribed = Iscritto
downloads-speed-up = { $speed }/s su
downloads-broken-some = { $count } con file mancanti
downloads-tag-watched = Visto

## PlayerDelays.qml

player-delays-title = Ritardo
player-delays-subtitles = Sottotitoli
player-delays-audio = Audio
player-delays-subtitles-earlier = Sottotitoli 0,1 s prima
player-delays-subtitles-later = Sottotitoli 0,1 s dopo
player-delays-audio-earlier = Audio 0,1 s prima
player-delays-audio-later = Audio 0,1 s dopo
player-delays-reset = Torna a 0 fino al file successivo
player-delays-none = Nessun ritardo

## TrackPicker.qml

track-picker-off = Off

## RollControls.qml

roll-controls-window = { $ahead } pronti: episodi da { $next } a { $through } di { $total }
roll-controls-window-watched = { $ahead } pronti: episodi da { $next } a { $through } di { $total }, { $watched } visti
roll-controls-more = Scarica altri { $count }
roll-controls-more-tip = Scarica subito i prossimi episodi. I download progressivi riprendono quando sei in pari.
roll-controls-fewer-tip = Tienine uno in meno in anticipo
roll-controls-ahead = { $count } in anticipo
roll-controls-further-tip = Tienine uno in più in anticipo
roll-controls-all = Scarica tutti
roll-controls-all-tip = Smetti di tenerne pochi pronti e scarica ogni episodio rimasto
roll-controls-all-question = Scaricare tutti i { $count } episodi rimasti?

## PlayerChrome.qml

player-chrome-delays = Ritardo sottotitoli e audio
player-chrome-audio = Traccia audio
player-chrome-subtitles = Sottotitoli
player-chrome-subtitles-off = Sottotitoli off
player-chrome-casting-to = Trasmissione a { $device }
player-chrome-cast = Trasmetti a una TV
player-chrome-mark-watched = Segna come visto
player-chrome-shortcuts = Scorciatoie da tastiera
player-chrome-fullscreen = Schermo intero
player-chrome-exit-fullscreen = Esci da schermo intero
player-chrome-stay = Resta
player-chrome-skip-intro = Salta intro
player-chrome-skip-outro = Salta outro
player-chrome-playing-on = In riproduzione su { $device }
player-chrome-replay = Rivedi

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = Indietro di 10 secondi
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = Avanti di 10 secondi
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = Riproduci qui

## PlayerPage.qml

player-title = Player
player-next = Prossimo
player-next-season = Prossima stagione
player-extra-no-next = Un extra non ha un episodio successivo
player-last-episode = Questo è l'ultimo episodio
player-extra-no-previous = Un extra non ha un episodio precedente
player-first-episode = Questo è il primo episodio
player-resumed-at = Ripreso da { $time }
player-start-over = Ricomincia
player-audio-track = Audio: { $track }
player-subtitles-track = Sottotitoli: { $track }
player-subtitles-on = Sottotitoli: on
player-subtitles-off = Sottotitoli off
player-no-subtitles = Questo file non ha sottotitoli
player-delay-seconds = { $value } s
player-audio-delay = Ritardo audio { $value }
player-subtitle-delay = Ritardo sottotitoli { $value }
player-volume = Volume { $volume }
player-speed = Velocità { $speed }×
player-hold-fast = 2× tenendo premuto
player-no-chapters = Questo file non ha capitoli
player-last-chapter = Questo è l'ultimo capitolo
player-chapter = Capitolo { $number }
player-chapter-titled = Capitolo { $number }: { $title }
player-screenshot-saved = Salvato in Immagini/Anibeam
player-skipped-intro = Intro saltata
player-skipped-outro = Outro saltata
player-undo = Annulla
player-not-tracked-because = Non tracciato: { $reason }.
player-outcome-said = { $tracker }: { $words }
player-outcome-failed = Impossibile aggiornare { $tracker }
player-outcome-ok = { $tracker } ok
player-outcome-at = { $tracker } a { $progress }
player-outcome-tracked = Tracciato
player-outcome-not-tracked = Non tracciato
player-outcome-could-not-update = Impossibile aggiornare la tua lista
player-outcome-tracked-list = Tracciato: { $list }
player-outcome-not-tracked-list = Non tracciato: { $list }
player-outcome-failed-list = Impossibile aggiornare la tua lista: { $list }
player-rated = Voto { $score }
player-score-failed = Impossibile salvare il voto
player-would-not-play = Questo episodio non si riproduce. Il file potrebbe essere danneggiato o sparito.
player-get-it-again = Scaricalo di nuovo
player-frame = Fotogramma { $number } a { $time }
player-audio-title = Audio
player-subtitles-title = Sottotitoli
player-cast-to = Trasmetti a
player-cast-looking = Ricerca di Chromecast e TV
player-cast-unreachable = Impossibile raggiungere la TV
player-cast-tv = TV
player-cast-stop = Interrompi la trasmissione a { $device }
player-cast-connecting = Connessione
player-cast-loading = Caricamento
player-cast-playing = In riproduzione
player-cast-paused = In pausa
player-cast-finished = Terminato
player-cast-stopped = Fermato
player-cast-device = { $device }, { $kind }
player-rate-prompt = Ultimo episodio tracciato. Vuoi votare questa serie?
player-rate = Vota
player-not-now = Non ora
player-rewatching = Stai rivedendo la serie?

## EndpointReposPanel.qml

endpoint-repos-panel-title = Elenchi di fonti
endpoint-repos-panel-could-not-start = Anibeam non è riuscito ad avviarlo. Riprova tra un attimo.
endpoint-repos-panel-needs-value = { $name } richiede un valore
endpoint-repos-panel-values-of = Valori di { $name }
endpoint-repos-panel-asks-again = { $name } versione { $version } chiede di nuovo
endpoint-repos-panel-needs-fields = Richiede { $fields } prima di cercare.
endpoint-repos-panel-no-longer-offered = Non più offerta dal suo elenco di fonti.
endpoint-repos-panel-update-requests-to = L'aggiornamento invia richieste a { $host }.
endpoint-repos-panel-unreadable = Impossibile leggere questo elenco di fonti. Fai clic su Aggiorna elenchi per riprovare.
endpoint-repos-panel-checking = Controllo
endpoint-repos-panel-add = Aggiungi
endpoint-repos-panel-fingerprint = Impronta della chiave  { $fingerprint }
endpoint-repos-panel-saving = Salvataggio
endpoint-repos-panel-install = Installa
endpoint-repos-panel-update = Aggiorna
endpoint-repos-panel-added-by-you = aggiunta da te
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = Aggiorna a v{ $version }
endpoint-repos-panel-add-value = Aggiungi il valore
endpoint-repos-panel-change = Cambia { $fields }
endpoint-repos-panel-asks-for = Chiede { $fields }.
endpoint-repos-panel-by-hand = Aggiungine una a mano
endpoint-repos-panel-name = Nome
endpoint-repos-panel-refreshing = Aggiornamento
endpoint-repos-panel-refresh = Aggiorna elenchi
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = Aggiungere questo elenco di fonti dal link?
endpoint-repos-panel-link-no-url = Questo link non contiene l'indirizzo di un elenco di fonti.
endpoint-repos-panel-link-not-a-url = Non è stato possibile leggere l'indirizzo dell'elenco di fonti in questo link.
endpoint-repos-panel-link-not-https = L'indirizzo dell'elenco di fonti in questo link non usa https, quindi non è stato aggiunto nulla.
endpoint-repos-panel-adult-name = { $name } (18+)

## SourceAttach.qml

source-attach-placeholder = Incolla l'indirizzo di un elenco di fonti
source-attach-what = Cos'è un elenco di fonti?
source-attach-recent = Usati prima
source-attach-added = { $count ->
    [one] Aggiunto { $name }: { $count } fonte attiva.
   *[other] Aggiunto { $name }: { $count } fonti attive.
}
source-attach-added-none = Aggiunto { $name }. Nessuna nuova fonte da attivare.
source-attach-waiting = { $count ->
    [one] { $names } chiede prima un valore.
   *[other] { $names } chiedono prima un valore.
}
source-attach-fill-in = Compila

## ScheduleSheet.qml

schedule-episodes-range = Episodi da { $first } a { $last }
schedule-day-format = ddd d MMM yyyy
schedule-month-format = MMMM yyyy
schedule-tile-day-format = d MMM
schedule-tile-month-format = MMM yyyy
schedule-some-time-in = Nel corso del { $year }
schedule-no-date-yet = Ancora senza data
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = Nessuna data
schedule-tile-last = Ultimo
schedule-tile-out = Uscito
schedule-ends-at = Finisce all'episodio { $number }
schedule-dated-by-site = { $count } datati da { $site }
schedule-dated-by-record = { $count } dai metadati
schedule-set-by-you = { $count } impostati da te
schedule-guessed-weekly = { $count } stimati settimanali
schedule-nothing-set = Ancora niente impostato
schedule-saved = Salvato
schedule-cleared = Note sul calendario cancellate
schedule-title = Episodi e date
schedule-season = Stagione { $number }
schedule-ask-agent = Chiedi a { $agent }
schedule-done-pasting = Fine
schedule-paste-list = Incolla una lista
schedule-agent-looking = { $agent } sta cercando le date. Non si salva niente finché non premi Salva.
schedule-agent-stopped = { $agent } si è fermato: { $error }
schedule-stop = Ferma
schedule-paste-placeholder = Incolla una lista di uscite, una tabella o un post
schedule-show-more = Mostra altri episodi
schedule-picked-one = Episodio { $number }:
schedule-picked = { $count ->
    [one] { $count } episodio:
   *[other] { $count } episodi:
}
schedule-date-placeholder = 7 gennaio, marzo 2027, 2027
schedule-set-date = Imposta data
schedule-weekly = Settimanale
schedule-not-last = Non l'ultimo
schedule-last-episode = Ultimo episodio
schedule-clear-date = Cancella data

## ShowPage.qml

show-title = Serie
show-runtime-each = { $runtime } l'uno
show-add-to-list = Aggiungi a lista
show-moving-to = Spostamento in { $list }
show-moved-to = Spostata in { $list }
show-relation-related = Correlata
show-relation-format = { $relation }, { $format }
show-no-poster = Nessuna locandina
show-reading-anilist = Lettura da AniList
show-not-in-library = Non nella tua libreria
show-get-episodes = Scarica episodi
show-trailer = Trailer
show-forecast = { $percent }% per te
show-because-you-watched = Perché hai visto
show-hidden-loved = { $count ->
    [one] Corrisponde a un tag nascosto che tendi ad apprezzare
   *[other] Corrisponde a { $count } tag nascosti che tendi ad apprezzare
}
show-you-gave-it = Le hai dato { $score }
show-story = Trama
show-related = Correlate
show-recommendations = Consigliate
show-from-anilist = Da AniList
show-reading-rest = Lettura del resto da AniList

## ConnectSheet.qml

connect-connected-to = Collegato a { $name }
connect-connect-to = Collega { $name }
connect-did-not-finish = L'accesso non è terminato
connect-finish-in-browser = Completa nel browser
connect-signed-in-anilist = Accesso come { $account }. La tua lista è nella pagina In visione.
connect-signed-in-mal = Accesso come { $account }. Gli episodi vengono segnati lì mentre guardi.
connect-page-open = La pagina di accesso di { $name } è aperta nel browser. Approva Anibeam lì e questa finestra si chiuderà da sola.
connect-page-opening = Apertura della pagina di accesso di { $name } nel browser.
connect-open-watching = Apri In visione
connect-done = Fatto
connect-open-again = Riapri la pagina di accesso
connect-client-secret = Client secret
connect-save-try-again = Salva e riprova
connect-change-client-id = Cambia il Client ID
connect-step-create-anilist = Crea il client su AniList
connect-step-create-mal = Crea l'app su MyAnimeList
connect-step-create-anilist-body = Apri le impostazioni sviluppatore di AniList, crea un nuovo client e incolla questo indirizzo nel campo Redirect URL esattamente com'è qui.
connect-step-create-mal-body = Apri la pagina API di MyAnimeList, crea un ID con App Type "other" e incolla questo indirizzo nel campo App Redirect URL esattamente com'è qui.
connect-open-developer-page = Apri la pagina sviluppatore
connect-copy-address = Copia l'indirizzo
connect-step-paste-id = Incolla l'ID dell'app
connect-step-paste-id-anilist = AniList lo chiama Client ID: il numero nella pagina del tuo nuovo client.
connect-step-paste-id-mal = MyAnimeList lo chiama Client ID: la stringa lunga nella pagina della tua nuova app.
connect-client-id = Client ID
connect-client-secret-web = Client secret (solo per app Web)
connect-step-connect-body = Si aprirà il browser per accedere a { $name } e approvare Anibeam.

## SettingsPage

settings-title = Impostazioni
settings-search-placeholder = Cerca impostazioni
settings-needs-attention = Richiede attenzione
settings-section-library = Libreria
settings-section-player = Lettore
settings-section-accounts = Account
settings-section-appearance = Aspetto
settings-section-playback = Riproduzione
settings-section-keys = Tastiera
settings-section-downloads = Download
settings-section-tracking = Monitoraggio
settings-section-connections = Connessioni
settings-section-plugins = Plugin
settings-section-browse = Esplora
settings-section-storage = Dati e archiviazione
settings-section-security = Sicurezza e privacy
settings-section-advanced = Avanzate
settings-section-about = Info
settings-section-supporters = Sostenitori
settings-section-developer = Sviluppatore
settings-results =
    { $count ->
        [one] { $count } impostazione trovata
       *[other] { $count } impostazioni trovate
    }
settings-results-none = Nessun risultato

settings-find-folders =
    .words = aggiungi cartella scansione riscansiona rimuovi fonte percorso collezione
settings-find-matching =
    .words = metadati info serie provider anilist tvmaze ordine abbina abbinamento
settings-find-hidden-shows =
    .words = nascoste nascondi mostra
settings-find-hidden-airing =
    .words = non mi interessa in onda mostra di nuovo
settings-find-calendar =
    .words = calendario ics ical in onda programmazione iscriviti
settings-find-anime-lists =
    .words = anilist myanimelist mal accedi collega login account scollega tracker
settings-find-main-list =
    .words = progressi schede principale tracker
settings-find-sync-now =
    .words = aggiorna progressi liste tracker sincronizza
settings-find-on-hold =
    .words = in pausa sospese inattive ferme giorni
settings-find-language =
    .words = lingua traduzione locale inglese italiano
settings-find-title-language =
    .words = titolo romaji inglese giapponese nome
settings-find-mode =
    .words = scuro chiaro sistema tema notte
settings-find-theme =
    .words = colore colori terminale desktop sistema tema fonte kitty schema base16 evidenziazione accento
settings-find-text-size =
    .words = font carattere parole più grande più piccolo zoom scala leggere accessibilità
settings-find-density =
    .words = compatto comodo spaziatura dimensione
settings-find-poster-size =
    .words = schede piccole medie grandi locandine
settings-find-grid-display =
    .words = compatta comoda griglia schede locandine titoli sotto vista
settings-find-out-now =
    .words = in onda usciti ora schede lista righe stile banner locandine
settings-find-out-now-cards =
    .words = in onda usciti ora griglia colonne righe layout
settings-find-reduce-motion =
    .words = animazioni accessibilità movimento
settings-find-app-icon =
    .words = logo launcher dock barra applicazioni finestra scuro icona
settings-find-skip-intros =
    .words = opening op automatico salta aniskip capitoli intro
settings-find-skip-outros =
    .words = ending ed titoli di coda automatico salta aniskip outro
settings-find-mpv-settings =
    .words = mpv.conf configurazione avanzate
settings-find-discord =
    .words = discord rich presence stato profilo
settings-find-next-episode =
    .words = prossimo episodio pulsante titolo riproduzione automatica fine
settings-find-subtitle-languages =
    .words = lingua traccia sottotitoli sub
settings-find-audio-languages =
    .words = lingua traccia doppiaggio dub giapponese audio
settings-find-start-over =
    .words = ripristina predefinito stile sottotitoli
settings-find-size =
    .words = scala dimensione sottotitoli
settings-find-position =
    .words = altezza margine posizione sottotitoli
settings-find-styled =
    .words = ass sovrascrivi forza stile
settings-find-font =
    .words = carattere font
settings-find-text-colour =
    .words = colore colori
settings-find-outline =
    .words = bordo contorno
settings-find-background =
    .words = riquadro sfondo opacità
settings-find-bold =
    .words = grassetto peso
settings-find-keys-player =
    .words = tastiera scorciatoie tasti hotkey
settings-find-keys-player-around =
    .words = tastiera scorciatoie schermo intero prossimo precedente episodio indietro
settings-find-keys-around =
    .words = tastiera scorciatoie indietro avanti clic destro menu schermo intero
settings-find-keys-anywhere =
    .words = tastiera scorciatoie tasti hotkey impostazioni esci
settings-find-torrent-client =
    .words = qbittorrent password nome utente indirizzo webui seedbox client torrent
settings-find-next-few =
    .words = progressivi progressivo episodi anticipo elimina visti tieni disco spazio
settings-find-seeding =
    .words = seed seeding carica upload rapporto ratio torrent stanze
settings-find-unsubscribe =
    .words = annulla iscrizione feed concluse finite
settings-find-delete-watched =
    .words = elimina visti finiti serie libera spazio disco pulisci cestino
settings-find-last-search =
    .words = download ricerca ricorda
settings-find-search-sources =
    .words = endpoint feed configurazione fonti
settings-find-source-lists =
    .words = repo endpoint firmati elenchi fonti jackett prowlarr
settings-find-share-tailscale =
    .words = telefono android tailnet remoto host condividi tailscale
settings-find-stream =
    .words = streaming riproduci trasmetti episodi telefono file
settings-find-devices =
    .words = fidati fiducia spegni blocca dispositivo tailscale
settings-find-paired =
    .words = abbina abbinamento abbinato dissocia telefono dispositivo rimuovi codice
settings-find-back-up =
    .words = esporta backup file json
settings-find-restore =
    .words = importa ripristina file json
settings-find-image-cache =
    .words = locandine cancella immagini disco cache
settings-find-files =
    .words = database dati configurazione cache cartella percorso
settings-find-help-folders =
    .words = aiuto cartella struttura nomi episodi stagioni film file
settings-find-help-else =
    .words = aiuto configurazione onboarding guida segnala bug problema
settings-find-version =
    .words = build novità changelog versione
settings-find-setup =
    .words = primo avvio guida onboarding ripeti configurazione
settings-find-updates =
    .words = stabile nightly canale controlla aggiornamenti
settings-find-developer-options =
    .words = debug tempi sviluppatore
settings-find-ratings =
    .words = imdb crediti voti
settings-find-tmdb =
    .words = tmdb themoviedb crediti film cinema
settings-find-usage =
    .words = registro utilizzo telemetria statistiche invia esporta
settings-find-licenses =
    .words = open source licenze gpl legale
settings-find-privacy-policy =
    .words = informativa privacy legale riservatezza
settings-find-supporters =
    .words = sostieni dona patreon ko-fi kofi sponsor discord
settings-find-time-format =
    .words = orologio ora 12h 24h formato am pm
settings-find-date-format =
    .words = data calendario aaaa yyyy mm gg dd formato
settings-find-update-after-watching =
    .words = auto segna aggiorna progresso tracker visto
settings-find-open-menu-on-add =
    .words = monitoraggio menu aggiungi libreria chiedi
settings-find-show-airing-time =
    .words = prossimo episodio onda conto alla rovescia calendario orario
settings-find-show-recommended =
    .words = consigliati per te scoperta home nascondi mostra

## SettingsDownloadsTab

settings-downloads-title = Download
settings-downloads-torrent-trying = Provo { $client }.
settings-downloads-torrent-answered = Connesso a { $client } { $version }.
settings-downloads-torrent-failed = { $client } non si è collegato. Controlla indirizzo e password qui sopra e riprova.
settings-downloads-torrent-untried = Non ancora provato.
settings-downloads-password-saved = Qui è salvata una password per questo client.
settings-downloads-password-anirss = Usa la password salvata dall'helper di ricerca; salvane una qui per non dipenderne più.
settings-downloads-password-none = Nessuna password salvata. Un client che salta l'accesso per questa macchina non ne ha bisogno.
settings-downloads-torrent-title = Client torrent
settings-downloads-which-client = Quale client
settings-downloads-pick-for-me = Auto
settings-downloads-my-own = Il mio
settings-downloads-built-in = Integrato
settings-downloads-add-client = Aggiungi
settings-downloads-name = Nome
settings-downloads-name-placeholder = Preso dal suo indirizzo
settings-downloads-address = Indirizzo
settings-downloads-username = Nome utente
settings-downloads-password = Password
settings-downloads-secret-saved = Salvata
settings-downloads-secret-unset = Non impostata
settings-downloads-save-to = Salva in
settings-downloads-save-to-client = La cartella di qBittorrent
settings-downloads-save-to-reset = Ripristina
settings-downloads-save-to-pick = Salva i download in
settings-downloads-connection = Connessione
settings-downloads-details = Dettagli
settings-downloads-details-torrent = Errore restituito da { $client }.
settings-downloads-test-trying = Prova in corso
settings-downloads-test-save = Salva e prova
settings-downloads-test = Prova
settings-downloads-roll-title = Download progressivi
settings-downloads-roll-big = Automatico per serie lunghe
settings-downloads-roll-ahead = Episodi in anticipo
settings-downloads-unit-episodes = episodi
settings-downloads-roll-over = Progressivi per serie oltre
settings-downloads-roll-watched = Episodi visti
settings-downloads-roll-delete = Elimina episodi visti
settings-downloads-keep-behind = Episodi visti da tenere
settings-downloads-seeding-title = Seeding
settings-downloads-seeding-rooms = Stanze Guarda insieme
settings-downloads-disk-title = Spazio su disco
settings-downloads-watched-on-disk = Episodi visti su disco
settings-downloads-watched-none = Nessuno
settings-downloads-subscriptions-title = Iscrizioni e ricerche
settings-downloads-last-search = Ricorda l'ultima ricerca
settings-downloads-prune = Annulla l'iscrizione alle serie concluse
settings-downloads-magnet = Link magnet
settings-downloads-magnet-anibeam = Li apre Anibeam
settings-downloads-magnet-other = Li apre un'altra app
settings-downloads-magnet-none = Nessuna app li apre
settings-downloads-magnet-use = Aprili in Anibeam
settings-downloads-unsaved = Modifiche non salvate
settings-downloads-discard = Scarta

## SettingsDeveloperTab

settings-developer-title = Sviluppatore
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds } s
settings-developer-switches = Interruttori
settings-developer-load-images = Carica immagini
settings-developer-overlay = Overlay caricamento pagina
settings-developer-hitboxes = Sovrapposizione hitbox (F3, G)
settings-developer-read-cache = Tieni le letture della libreria
settings-developer-poster-pool = Prepara le locandine in background
settings-developer-options = Opzioni sviluppatore
settings-developer-memory = Memoria
settings-developer-memory-unknown = Questo sistema non dice quanta memoria usa l'app.
settings-developer-in-use = In uso
settings-developer-peak = Picco
settings-developer-heap = Heap
settings-developer-files-mapped = File mappati
settings-developer-threads = Thread
settings-developer-give-back = Libera memoria
settings-developer-released = Da { $before } a { $after }
settings-developer-free-now = Libera ora
settings-developer-images-total = Immagini dall'avvio
settings-developer-images-total-line = { $decodes } decodificate, { $pixels } di pixel da { $disk } su disco, { $ms } ms
settings-developer-loads = Caricamenti di pagina
settings-developer-touring = Misura, { $at } di { $steps }
settings-developer-tour = Misura ogni pagina
settings-developer-copy-report = Copia report
settings-developer-col-page = Pagina
settings-developer-col-built = Creata
settings-developer-col-painted = Disegnata
settings-developer-col-settled = Completa
settings-developer-col-calls = Chiamate, dati
settings-developer-col-decodes = Decodifiche, tempo, pixel
settings-developer-col-items = Elementi
settings-developer-col-offscreen = Immagini fuori vista
settings-developer-col-memory = Memoria
settings-developer-load-no-images = { $page }, nessuna immagine
settings-developer-offscreen-of = { $offscreen } di { $total }
settings-developer-loads-empty = Apri una pagina qualsiasi e compare qui.
settings-developer-load-images-off = { $page }, immagini off
settings-developer-load-frames = { $frames } fotogrammi disegnati durante il caricamento; la pausa più lunga tra fotogrammi è stata { $gap }.
settings-developer-load-frames-timed-out = { $frames } fotogrammi disegnati durante il caricamento; la pausa più lunga tra fotogrammi è stata { $gap }. Tempo scaduto in attesa delle immagini dopo 15 s.
settings-developer-built = Creata
settings-developer-settled = Completa
settings-developer-core-data = Dati dal core
settings-developer-pixels = Pixel decodificati
settings-developer-page-items = Elementi nella pagina
settings-developer-cached-images = Immagini già in memoria
settings-developer-calls = Chiamate al core, prima le più lente
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  in cache
settings-developer-call = { $name }  { $ms } ms  { $size }  core { $core }, a QML { $qml }
settings-developer-decodes = Decodifiche più lente
settings-developer-decodes-line = { $count } decodifiche una dopo l'altra sul thread immagini, { $span } dalla prima all'ultima; { $requests } richieste, { $cached } già decodificate, { $blocked } bloccate
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } a { $w }x{ $h }  { $size }
settings-developer-decodes-none = Niente decodificato: ogni immagine era già in memoria.
settings-developer-images-were-off = Le immagini erano off.
settings-developer-scene = Di cosa è fatta la pagina
settings-developer-scene-line = { $items } elementi, { $offscreen } fuori dalla finestra; { $texts } testi, { $shapes } forme, { $icons } icone; { $images } immagini, { $imagesOffscreen } fuori dalla finestra con { $size }
settings-developer-copy-load = Copia questo caricamento
settings-developer-tour-title = Ogni pagina, immagini on e off
settings-developer-col-built-on = Creata, immagini on
settings-developer-col-built-off = Creata, immagini off
settings-developer-col-settled-on = Completa, on
settings-developer-col-settled-off = Completa, off
settings-developer-col-decodes-time = Decodifiche, tempo
settings-developer-col-data = Dati
settings-developer-tour-peak = Picco di memoria durante la misura { $size }
settings-developer-events = Eventi
settings-developer-event-rate = { $kind } { $count }/min, { $size }
settings-developer-events-filter = Filtra per parole, tipo o fase
settings-developer-event-plain = { $message }   (semplice: { $plain })
settings-developer-copy-events = Copia eventi

## SettingsKeysTab

settings-keys-title = Tastiera
settings-keys-player = Nel player
settings-keys-player-around = Muoversi nel player
settings-keys-around = Muoversi
settings-keys-anywhere = Ovunque

## KeyHelp

key-help-title = Scorciatoie da tastiera
key-help-group-playback = Riproduzione
key-help-group-navigation = Navigazione
key-help-group-library = Libreria
key-help-key-space = Spazio / K
key-help-key-left-right = Sinistra / Destra
key-help-key-ctrl-right = Ctrl+Destra
key-help-key-backspace = Backspace
key-help-key-up-down = Su / Giù
key-help-key-hold = Tieni premuto sul video
key-help-key-page = Pag Su / Pag Giù
key-help-key-home-end = Home / Fine
key-help-key-escape = Esc
key-help-key-alt-left = Alt+Sinistra
key-help-key-alt-right = Alt+Destra
key-help-key-shift-f10 = Maiusc+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / o Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+Spazio
key-help-key-shift-space = Maiusc+Spazio
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = Riproduci o pausa
key-help-seek-5 = Salta di 5 s
key-help-seek-10 = Salta di 10 s
key-help-skip = Salta intro o outro, o avanza di 90 s
key-help-frame-step = Un fotogramma indietro o avanti
key-help-speed = Più lento o più veloce, a passi di 0,25
key-help-normal-speed = Velocità normale
key-help-volume = Volume su o giù di 5
key-help-mute = Muto
key-help-subtitles-toggle = Mostra o nascondi i sottotitoli
key-help-subtitle-delay = Ritardo sottotitoli 100 ms prima o dopo
key-help-audio-delay = Ritardo audio 100 ms prima o dopo
key-help-hold-speed = Velocità 2× tenendo premuto
key-help-screenshot = Salva uno screenshot in Immagini
key-help-episode = Episodio successivo o precedente
key-help-chapter = Capitolo precedente o successivo
key-help-start-end = Vai all'inizio o all'outro
key-help-fullscreen = Schermo intero
key-help-escape-player = Chiudi ciò che è aperto, o esci da schermo intero, o esci dal lettore
key-help-toggle-list = Mostra o nascondi questa lista
key-help-library-search = Libreria e ricerca
key-help-search-page = Cerca in questa pagina
key-help-activity = Attività
key-help-settings = Impostazioni
key-help-quit = Esci
key-help-forward = Avanti
key-help-escape-app = Chiudi ciò che è aperto, o torna indietro
key-help-context-menu = Il menu del clic destro
key-help-pick-card = Seleziona una scheda per agire su più schede
key-help-pick-range = Seleziona tutte le schede fino a questa
key-help-pick-all = Seleziona tutte le schede visibili

## SettingsAboutTab

settings-about-title = Info
settings-about-update-failed = L'aggiornamento non è terminato. Riprova, o scaricalo dalla pagina della release.
settings-about-update-ready = { $version } è pronto da installare.
settings-about-update-command = È disponibile la { $version }. Aggiorna con { $command }
settings-about-update-progress = { $headline }, { $detail }
settings-about-update-source = È disponibile la { $version }. Questa copia è compilata dai sorgenti: fai pull e ricompila.
settings-about-update-elsewhere = È disponibile la { $version }, senza installer per questo computer.
settings-about-version = Versione
settings-about-build = Anibeam { $build }
settings-about-whats-new = Novità
settings-about-install = Installa { $version }
settings-about-setup = Configurazione
settings-about-run-setup = Ripeti configurazione
settings-about-updates = Aggiornamenti
settings-about-stable = Stabile
settings-about-nightly = Nightly
settings-about-check-now = Controlla ora
settings-about-developer = Opzioni sviluppatore
settings-about-credits = Crediti
settings-about-usage = Registro di utilizzo
settings-usage-keep = Tieni un registro di utilizzo locale
settings-usage-summary = { $days ->
    [one] { $days } giorno
   *[other] { $days } giorni
}, { $events ->
    [one] { $events } voce
   *[other] { $events } voci
}
settings-usage-empty = Ancora nulla nel registro
settings-usage-download = Scarica
settings-usage-filter = Registro di utilizzo (*.json)
settings-usage-send = Scarica e invia
settings-usage-clear = Cancella
settings-usage-clear-confirm = Cancellare il registro di utilizzo?
settings-usage-preview-title = Cosa verrà inviato
settings-usage-preview-send = Invia una volta
settings-usage-saved = Salvato in { $path }
settings-usage-sent = Registro di utilizzo inviato. Grazie.
settings-usage-send-failed = Impossibile inviare il registro di utilizzo: { $error }
settings-usage-send-not-started = Impossibile avviare l'invio. Il file è salvato in { $path }
settings-usage-cleared = Registro di utilizzo cancellato
settings-about-ratings = Voti
settings-about-ratings-helper = Dati concessi da IMDb (https://www.imdb.com). Usati con permesso.
settings-about-series-helper = AniList e TVmaze. Dettagli degli episodi e immagini da ani.zip, con dati di AniDB e TheTVDB. Tempi di salto da AniSkip.
settings-about-logos-credit = Loghi trasparenti forniti da fanart.tv
settings-about-tmdb-credit = Questo prodotto utilizza l'API di TMDB, ma non è approvato né certificato da TMDB.
settings-about-contribute = Contribuisci
settings-about-help-contribute = Aiuta a contribuire
settings-about-help-translate = Aiuta a tradurre
settings-about-legal = Note legali e crediti
settings-about-licenses = Licenze open source
settings-about-privacy-policy = Informativa sulla privacy
settings-about-link-website = Sito web
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = Lettore
settings-tracking-title = Monitoraggio
settings-tracking-behavior = Comportamento
settings-tracking-update-after-watching = Aggiorna il progresso dopo la visione
settings-tracking-open-menu-on-add = Apri il menu di monitoraggio all'aggiunta alla libreria
settings-tracking-show-airing-time = Mostra l'orario del prossimo episodio
settings-connections-title = Connessioni
settings-connections-tailnet-details = Indirizzi e dispositivi Tailnet
settings-connections-open-advanced = Apri in Avanzate

## SettingsPluginsTab

settings-plugins-title = Plugin
settings-plugins-empty = Nessun plugin installato
settings-plugins-languages = Lingue
settings-plugins-language-progress =
    { $done ->
        [one] { $done } su { $total } tradotto
       *[other] { $done } su { $total } tradotti
    }
settings-plugins-language-changes =
    { $count ->
        [one] 1 parola cambiata
       *[other] { $count } parole cambiate
    }
settings-plugins-language-problems =
    { $count ->
        [one] 1 errore nei file
       *[other] { $count } errori nei file
    }
settings-plugins-open-folder = Apri la cartella delle lingue
settings-browse-title = Esplora
settings-browse-discovery = Scoperta
settings-browse-show-recommended = Mostra Consigliati per te
settings-browse-airing = In onda ora
settings-appearance-datetime = Data e ora
settings-appearance-time-format = Formato ora
settings-appearance-date-format = Formato data
settings-appearance-format-system = Sistema
settings-appearance-time-24h = 24 ore
settings-appearance-time-12h = 12 ore
settings-storage-title = Dati e archiviazione
settings-security-title = Sicurezza e privacy
settings-advanced-title = Avanzate
settings-advanced-tailnet = Tailnet
settings-supporters-title = Sostenitori
settings-supporters-ways = Sostieni Anibeam
settings-supporters-coming-soon = In arrivo
settings-supporters-contact = Comunità
settings-supporters-join-discord = Unisciti su Discord

## SettingsPlaybackTab

settings-playback-title = Riproduzione
settings-playback-skip-intros = Salta le intro
settings-playback-skip-intros-tip = Oltrepassa da solo la sigla iniziale quando si sa dov'è. Un pulsante Annulla ti riporta indietro.
settings-playback-skip-outros = Salta le outro
settings-playback-skip-outros-tip = Oltrepassa da solo la sigla finale e i titoli di coda quando si sa dove sono. Un pulsante Annulla ti riporta indietro.
settings-playback-name-next = Mostra il titolo del prossimo episodio
settings-playback-name-next-tip = Se disattivato, il pulsante del prossimo episodio verso la fine mostra solo il numero per evitare spoiler.
settings-playback-crop-bars = Ritaglia le bande nere
settings-playback-crop-bars-tip = Elimina le bande presenti nel video così l'immagine riempie di più il tuo schermo. Non si perde nulla dell'immagine reale.
settings-playback-languages = Lingue
settings-playback-subtitle-languages = Lingue dei sottotitoli
settings-playback-subtitle-languages-tip = Ogni episodio parte con la prima lingua della tua lista per cui il file ha i sottotitoli.
settings-playback-audio-languages = Lingue dell'audio
settings-playback-audio-languages-tip = Ogni episodio parte con la prima lingua parlata della tua lista presente nel file.
settings-playback-language-more = Altre
settings-playback-language-up = Sposta su { $language }
settings-playback-language-remove = Rimuovi { $language }
settings-playback-language-files = { $count ->
    [one] { $count } file: { $spellings }
   *[other] { $count } file: { $spellings }
}
settings-playback-scan = Scansiona libreria
settings-playback-scan-tip = Legge quali lingue di sottotitoli e audio hanno i tuoi video per fartele scegliere. Non modifica alcun file.
settings-playback-scan-stop = Ferma scansione
settings-playback-discord = Mostra cosa guardi su Discord
settings-playback-discord-check-failed = Anibeam non è riuscito a controllare Discord. Riprova tra un attimo.
settings-playback-discord-unavailable = Questa build non ha un'applicazione Discord.
settings-playback-discord-connected = Collegato a Discord
settings-playback-discord-not-connected = Non collegato
settings-playback-discord-no-discord = Nessun Discord trovato
settings-playback-discord-refused = Discord ha rifiutato: { $reason }
discord-ask-wants = { $name } vuole unirsi
discord-ask-start-room = Avvia stanza
discord-ask-let-in = Fai entrare
discord-ask-no = No
settings-playback-discord-blocked = Bloccati su Discord
room-panel-discord = Su Discord
room-panel-discord-open = Aperta
room-panel-discord-invite = Solo su invito
room-panel-control = Chi controlla la riproduzione
room-panel-control-everyone = Tutti
room-panel-control-host = Solo l'host
room-panel-control-about = Decide chi controlla play, pausa e salti per tutta la stanza
room-panel-control-about-episode = Solo l'host sceglie quale episodio guarda la stanza
settings-playback-advanced = Avanzate
settings-playback-my-mpv = Usa le mie impostazioni mpv
settings-playback-no-mpv-conf = Nessun file di impostazioni mpv trovato. Metti le tue opzioni in mpv.conf, poi attiva questa opzione.

## SliderRow

slider-row-spoken-unit = { $name }, in { $unit }
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = Account
settings-accounts-syncing = Sincronizzazione delle liste
settings-accounts-synced = Liste sincronizzate
settings-accounts-lists = Le tue liste di anime
settings-accounts-progress = Progressi
settings-accounts-main-list = Lista principale
settings-accounts-local-lists = Liste su questo computer
settings-accounts-local-lists-helper =
    { $count ->
        [one] Una serie ha
       *[other] { $count } serie hanno
    } uno stato o un voto solo qui.
settings-accounts-nothing-to-move = Niente da spostare
settings-accounts-sync-now = Sincronizza ora
settings-accounts-move-on-hold = Sposta in In pausa
settings-accounts-after-line = Giorni senza riprodurre un episodio
settings-accounts-days-unit = giorni

## SettingsAccountsTab: the phone app

settings-phone-online = Online
settings-phone-offline = Offline
settings-phone-untrusted = Nessun accesso a questo computer
settings-phone-stream = Streaming episodi
settings-phone-host-service = Servizio host
settings-tailnet-home-network = Condividi sulla rete domestica
settings-phone-not-running = Non attivo
settings-phone-running = Attivo
settings-phone-copy-command = Copia comando
settings-phone-command-copied = Comando copiato
settings-phone-nobody = Nessun accesso: Tailscale non ha indicato alcun utente per questo dispositivo
settings-phone-people = Persone
settings-phone-own-profile = Profilo di questo computer
settings-phone-person-own-devices =
    { $count ->
        [0] Questo computer
        [one] Questo computer e { $count } dispositivo
       *[other] Questo computer e { $count } dispositivi
    }
settings-phone-person-devices =
    { $count ->
        [one] { $count } dispositivo
       *[other] { $count } dispositivi
    }
settings-phone-devices = Dispositivi sulla tua tailnet
settings-phone-address-copied = Indirizzo copiato

## SettingsConnectionsTab: host

settings-host-title = Host
settings-computers-title = Computer
settings-computers-intro = Altri computer con Anibeam di cui questo legge le librerie. Aggiungine uno con l'indirizzo mostrato nelle sue impostazioni Host.
settings-computers-address = Indirizzo, come desk:8790
settings-computers-add = Aggiungi
settings-computers-none = Nessun computer aggiunto.
settings-computers-test = Prova
settings-computers-testing = Prova in corso…
settings-computers-pair = Abbina
settings-computers-forget = Dimentica
settings-computers-forget-question = Smettere di leggere { $name }?
settings-computers-state-unread = Non ancora letto
settings-computers-state-online = Online · { $series } serie · { $episodes } episodi
settings-computers-state-offline = Non raggiungibile
settings-computers-state-pair-first = Abbina per leggerlo
settings-computers-paired = Abbinato
settings-computers-unpaired = Abbina per inviare e modificare
settings-computers-test-serving = { $name } condivide { $series } serie e { $episodes } episodi con questo computer.
settings-computers-test-not-sharing = { $name } ha risposto ma non condivide la sua libreria: { $reason }
settings-computers-test-needs-pairing = Quel computer risponde solo dopo l'abbinamento. Abbinalo prima.
settings-computers-test-refused = Quel computer ha rifiutato: { $reason }
settings-computers-test-unreachable = Impossibile connettersi: { $reason }
settings-computers-test-not-anibeam = Non è Anibeam: { $reason }
settings-computers-pair-title = Abbina con { $host }
settings-computers-pair-code = Controlla che { $host } mostri questo codice, poi scegli Fidati su entrambi i computer.
settings-computers-pair-trust = Fidati
settings-computers-pair-waiting = In attesa che { $host } si fidi di questo computer…
settings-computers-pair-done = Abbinato con { $host }.
settings-computers-pair-declined = L'abbinamento non è stato accettato sull'altro computer.
settings-computers-pair-failed = Impossibile abbinarsi a quel computer: { $reason }
settings-computers-default = Mostrate per impostazione predefinita
settings-computers-default-line = Le librerie che Libreria e Home mostrano all'apertura di Anibeam.
library-picker-button = Mostra librerie
library-picker-title = Librerie mostrate
library-picker-here = Questo computer
library-picker-away = Non raggiungibile, mostra l'ultimo contenuto
library-picker-fallback = Mostrata perché non è stato possibile leggere nessun'altra libreria
settings-host-switch = Ospita la tua libreria per altri dispositivi
settings-host-starting = Avvio
settings-host-stopping = Arresto
settings-host-failed = Impossibile avviare: { $reason }
settings-host-stop-failed = Impossibile arrestare: { $reason }
settings-host-failed-unknown = errore sconosciuto
settings-host-on-while-open = Attivo solo mentre Anibeam è aperto
settings-host-running = Attivo, anche dopo disconnessione e riavvii
settings-host-running-session = Attivo solo durante la sessione
settings-host-reach = Dispositivi che possono guardare
settings-host-reach-none = Nessun altro dispositivo sulla tua tailnet

## SettingsAboutTab: the questions people ask most

settings-about-help = Aiuto
settings-help-folders = Come devono essere le mie cartelle?
settings-help-more = Altro?
settings-help-report = Segnala un problema

## SettingsPlaybackTab: subtitles

settings-subtitles-title = Sottotitoli
settings-subtitles-reset-done = Stile dei sottotitoli ripristinato ai valori predefiniti
settings-subtitles-size = Dimensione
settings-subtitles-position = Posizione
settings-subtitles-top = In alto
settings-subtitles-middle = Al centro
settings-subtitles-bottom = In basso
settings-subtitles-styled = Sottotitoli con stile
settings-subtitles-styled-tip = Alcuni sottotitoli hanno font, colori e dimensioni propri. Scegli quanto mantenerne.
settings-subtitles-as-made = Così come sono
settings-subtitles-as-made-tip = Esattamente come li ha creati l'autore. Le tue impostazioni qui sopra non si applicano.
settings-subtitles-size-only = La mia dimensione
settings-subtitles-size-only-tip = Mantiene font e colori dell'autore, usando la tua dimensione e posizione.
settings-subtitles-mine = Il mio stile
settings-subtitles-mine-tip = Usa il tuo font, i tuoi colori e la tua dimensione per ciò che viene detto. Le scritte sullo schermo restano così come sono.
settings-subtitles-font = Font
settings-subtitles-font-default = Predefinito
settings-subtitles-font-search = Cerca font
settings-subtitles-bold = Grassetto
settings-subtitles-text-colour = Colore testo
settings-subtitles-outline = Contorno
settings-subtitles-outline-colour = Colore contorno
settings-subtitles-shadow = Ombra
settings-subtitles-box = Riquadro di sfondo
settings-subtitles-start-over = Ripristina stile sottotitoli
settings-subtitles-reset = Ripristina
privacy-hidden-name = Nascosto

## SettingsAboutTab: storage and backup

settings-data-backed-up = Backup in { $path }
settings-data-restore-finished = Ripristino completato
settings-data-images-removed =
    { $count ->
        [one] { $count } immagine rimossa
       *[other] { $count } immagini rimosse
    }
settings-data-summary = { $parts }.
settings-data-summary-folders =
    { $count ->
        [one] { $count } cartella aggiunta
       *[other] { $count } cartelle aggiunte
    }
settings-data-summary-series = { $count } serie create
settings-data-summary-matches =
    { $count ->
        [one] { $count } abbinamento applicato
       *[other] { $count } abbinamenti applicati
    }
settings-data-summary-views =
    { $views ->
        [one] { $views } visione
       *[other] { $views } visioni
    } e { $episodes ->
        [one] { $episodes } episodio finito
       *[other] { $episodes } episodi finiti
    } uniti
settings-data-summary-resume-points =
    { $count ->
        [one] { $count } punto di ripresa unito
       *[other] { $count } punti di ripresa uniti
    }
settings-data-summary-accounts =
    { $count ->
        [one] { $count } account di lista importato
       *[other] { $count } account di lista importati
    }
settings-data-summary-fixes =
    { $count ->
        [one] Correzioni salvate applicate a { $count } file.
       *[other] Correzioni salvate applicate a { $count } file.
    }
settings-data-summary-unavailable =
    { $count ->
        [one] { $count } cartella non è stata trovata su questo computer.
       *[other] { $count } cartelle non sono state trovate su questo computer.
    }
settings-data-summary-left-out = Esclusi: { $fields }.
settings-data-backup = Backup
settings-data-back-up-library = Backup della libreria
settings-data-last-written = Ultimo salvataggio in { $path }
settings-data-open-folder = Apri cartella
settings-data-private = Includi gli accessi, salvati come testo semplice
settings-data-restore-from = Ripristina da un backup
settings-data-image-cache = Cache immagini
settings-data-cache-unmeasured = Impossibile misurare la cache immagini
settings-data-cache-size =
    { $count ->
        [one] { $size } in { $count } immagine
       *[other] { $size } in { $count } immagini
    }
settings-data-cache-empty = Nessuna immagine in cache
settings-data-remove-images =
    { $count ->
        [one] Rimuovere { $count } immagine?
       *[other] Rimuovere { $count } immagini?
    }
settings-data-files = Dove Anibeam tiene i suoi file
settings-data-files-database = Database della libreria
settings-data-files-data = Dati
settings-data-files-settings = Impostazioni
settings-data-files-cache = Cache
settings-data-backup-filter = Backup di Anibeam (*.json)
settings-data-all-files-filter = Tutti i file (*)
settings-data-backing-up = Backup in corso
settings-data-restoring = Ripristino

## SettingsLibraryTab

settings-library-title = Libreria
settings-library-not-scanned = Non ancora scansionata
settings-library-scan-nothing-changed = Niente è cambiato
settings-library-scan-added = { $count } aggiunte
settings-library-scan-changed = { $count } cambiate
settings-library-scan-removed = { $count } rimosse
settings-library-scan-in-folder = { $folder }: { $what }
settings-library-tried-first = Provato per primo
settings-library-tried-second = Provato per secondo
settings-library-tried-third = Provato per terzo
settings-library-tried-fourth = Provato per quarto
settings-library-tried-nth = Provato per { $number }º
settings-library-folders = Cartelle
settings-library-rescan-started = Nuova scansione avviata
settings-library-load-failed = Impossibile leggere le tue cartelle
settings-library-scanned = Scansionata { $when }
settings-library-add-a-folder = Aggiungi cartella
settings-library-scan-all = Scansiona tutto
settings-library-scan-started = Scansione avviata
settings-library-matching = Abbinamento
settings-library-try-first = Prova prima
settings-library-check-matches = Controlla gli abbinamenti
settings-library-show-hidden = Mostra serie nascoste
settings-library-hidden-from-airing = Nascoste da In onda ora
settings-library-hidden-from-airing-empty = Ancora niente
settings-library-show-again = Mostra di nuovo
settings-hidden-airing-filter = Filtra i titoli
settings-hidden-airing-ended =
    { $count ->
        [one] Una serie non più in onda è uscita dalla lista
       *[other] { $count } serie non più in onda sono uscite dalla lista
    }
settings-library-calendar-feed = Orari di messa in onda in un calendario
settings-library-calendar-file = File calendario
settings-library-path-copied = Percorso copiato
settings-library-open-folder = Apri cartella
settings-library-notifications = Notifiche
settings-library-shows = Serie
settings-library-notify-new = Avvisami dei nuovi episodi
settings-library-folder-added = Cartella aggiunta, scansione in corso

## SettingsAppearanceTab

settings-appearance-language = Lingua
settings-appearance-title-language = Mostra i titoli in
settings-appearance-series-logos = Mostra i loghi al posto dei titoli
settings-appearance-logo-language = Lingua dei loghi
settings-appearance-logo-language-titles = Come i titoli
settings-appearance-logo-language-english = Inglese
settings-appearance-logo-language-japanese = Giapponese
settings-appearance-fanart-key = Chiave fanart.tv
settings-appearance-fanart-key-placeholder = Chiave personale
settings-appearance-fanart-key-saved = Chiave salvata
settings-appearance-fanart-key-removed = Chiave rimossa
settings-appearance-title-language-english = Inglese
settings-appearance-language-system = Come il sistema ({ $language })
settings-appearance-text-smaller = Più piccolo
settings-appearance-text-normal = Normale
settings-appearance-text-large = Grande
settings-appearance-text-larger = Più grande
settings-appearance-text-largest = Massimo
settings-appearance-title = Aspetto
settings-appearance-mode = Modalità
settings-appearance-mode-dark = Scuro
settings-appearance-mode-light = Chiaro
settings-appearance-mode-system = Sistema
settings-appearance-theme-desktop = Desktop
settings-appearance-theme = Tema
settings-theme-create = Crea il tuo
settings-theme-edit = Modifica tema
settings-theme-name = Nome
settings-theme-default-name = Il mio tema
settings-theme-background = Sfondo
settings-theme-accent = Accento
settings-theme-more = Altri colori
settings-theme-surface = Pannelli
settings-theme-raised = Pannelli rialzati
settings-theme-lines = Linee
settings-theme-text = Testo
settings-theme-text-dim = Testo tenue
settings-theme-red = Rosso
settings-theme-orange = Arancione
settings-theme-yellow = Giallo
settings-theme-green = Verde
settings-theme-teal = Verde acqua
settings-theme-blue = Blu
settings-theme-purple = Viola
settings-theme-hue = Tonalità
settings-theme-shade = Sfumatura
settings-theme-hex = Codice colore
settings-theme-delete-ask = Eliminare { $name }?
settings-theme-taken-light = { $name } ha già una versione chiara
settings-theme-taken-dark = { $name } ha già una versione scura
settings-theme-save-failed = Impossibile salvare il tema
settings-appearance-app-icon = Icona app
settings-appearance-icon-default = Predefinita
settings-appearance-icon-default-name = Icona app predefinita
settings-appearance-icon-dark = Scura
settings-appearance-icon-dark-name = Icona app scura
settings-appearance-size-motion = Dimensione e movimento
settings-appearance-text-size = Dimensione testo
settings-appearance-density = Densità
settings-appearance-density-compact = Compatta
settings-appearance-density-normal = Normale
settings-appearance-density-comfortable = Comoda
settings-appearance-poster-size = Dimensione locandine
settings-appearance-poster-small = Piccole
settings-appearance-poster-medium = Medie
settings-appearance-poster-large = Grandi
settings-appearance-grid-display = Titoli
settings-appearance-grid-compact = Sulla locandina
settings-appearance-grid-comfortable = Sotto
settings-appearance-out-now = Stile "Usciti ora" in In onda
settings-appearance-out-now-cards = Schede
settings-appearance-out-now-list = Lista
settings-appearance-out-now-grid = Dimensione griglia "Usciti ora"
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = Movimento
settings-appearance-motion-full = Completo
settings-appearance-motion-reduced = Ridotto

## FeedPage

feed-title = Feed
feed-aired = { $episode } uscito { $when }
feed-downloaded = File scaricato { $when }
feed-section-this-week = Questa settimana
feed-section-earlier = Prima
feed-latest-out = Ultimo uscito { $when }
feed-section-coming-soon = In arrivo
feed-this-week-count = { $count } questa settimana
feed-section-everything-else = Tutto il resto
feed-out-this-week = { $count } usciti questa settimana
feed-nothing-scheduled = Ancora niente in programma.
feed-next = Prossimo: { $title } tra { $countdown }
feed-nothing-new = Niente di nuovo questa settimana.
feed-new-this-week =
    { $count ->
        [one] { $count } nuovo episodio questa settimana.
       *[other] { $count } nuovi episodi questa settimana.
    }
feed-sort-recent = Usciti di recente
feed-sort-upcoming = In arrivo
feed-failed-title = Il feed non si è caricato
feed-empty-title = Ancora niente qui
feed-add-folder = Aggiungi cartella
feed-airing-now = In onda ora

## RecommendedPage

recommended-title = Consigliati per te
recommended-ranked-minutes = Ordinati { $minutes } min fa
recommended-ranked-hours = Ordinati { $hours } h fa
recommended-ranked-days = Ordinati { $days } g fa
recommended-scope-name = Consigliati da
recommended-scope-all = Tutti
recommended-scope-library = In libreria
recommended-scope-list = In lista
recommended-ranking = Ordinamento
recommended-rank-again = Riordina
recommended-no-scores-title = Prima vota qualche serie
recommended-no-list-title = Ancora niente da cui imparare
recommended-never-fitted-title = Ordino le tue serie
recommended-nothing-left-title = Qui non resta niente

## MoveListsSheet

move-lists-moving =
    { $count ->
        [one] Spostamento di 1 serie su { $site }
       *[other] Spostamento di { $count } serie su { $site }
    }
move-lists-score = voto { $score }
move-lists-title = Sposta la tua lista su { $site }
move-lists-head-show = Serie
move-lists-head-here = Su questo computer
move-lists-head-tracker = Ora su { $site }
move-lists-nothing = Niente
move-lists-not-on-list = Non nella tua lista
move-lists-not-now = Non ora
move-lists-move =
    { $count ->
        [one] Sposta 1 serie
       *[other] Sposta { $count } serie
    }

## StatsPage

stats-title = Statistiche
stats-month-jan = Gen
stats-month-feb = Feb
stats-month-mar = Mar
stats-month-apr = Apr
stats-month-may = Mag
stats-month-jun = Giu
stats-month-jul = Lug
stats-month-aug = Ago
stats-month-sep = Set
stats-month-oct = Ott
stats-month-nov = Nov
stats-month-dec = Dic
stats-nothing-yet = Ancora niente
stats-ranked-episodes =
    { $count ->
        [one] { $count } ep
       *[other] { $count } ep
    }
stats-empty-title = Ancora niente di visto
stats-open-library = Libreria
stats-hours-watched = ore guardate
stats-episodes-label =
    { $count ->
        [one] episodio
       *[other] episodi
    }
stats-series-finished = serie finite
stats-none = Nessuno
stats-busiest-month = mese più pieno
stats-by-month = Per mese
stats-month-hours = { $hours } h
stats-top-genres = Generi preferiti
stats-top-studios = Studi preferiti
stats-seasons-watched = Stagioni viste
stats-most-watched = I più visti
stats-recap-title = Il mio anno in anime
stats-recap-hours = ore
stats-recap-episodes = episodi
stats-recap-top-genre = genere preferito
stats-save-image = Salva come immagine
stats-save-dialog-title = Salva il riepilogo
stats-save-filter-png = Immagine PNG (*.png)
stats-recap-saved = Riepilogo salvato
stats-recap-save-failed = Impossibile salvare il riepilogo
stats-score-distribution = Distribuzione dei voti
stats-average-score = Media { $score }

## TrackerRow

tracker-row-connected = Collegato come { $user }, sincronizzato { $when }
tracker-row-unknown-user = ?
tracker-row-never = mai
tracker-row-waiting = In attesa della tua approvazione nel browser
tracker-row-not-connected = Non collegato
tracker-row-link = Collega
tracker-row-open-again = Riapri
tracker-row-open-again-tip = Riapri la pagina di accesso
tracker-row-disconnect = Scollega
tracker-row-disconnect-question = Scollegare { $name }? Il tuo accesso verrà rimosso.
tracker-row-secret-saved = Per questa app è salvato un client secret.
tracker-row-remove-secret = Rimuovilo
tracker-row-secret-removed = Client secret rimosso
tracker-row-add-secret = Aggiungi client secret
tracker-row-secret-placeholder = Client secret
tracker-row-save-connect = Salva e collega

## RemoveSheet

remove-unsubscribe-delete = Annulla iscrizione ed elimina
remove-unsubscribe-torrents = Annulla iscrizione e rimuovi torrent
remove-unsubscribe = Annulla iscrizione
remove-delete-files = Rimuovi ed elimina file
remove-torrents =
    { $count ->
        [one] Rimuovi il torrent
       *[other] Rimuovi i torrent
    }
remove-also-torrents =
    { $count ->
        [one] Rimuovi anche il suo torrent
       *[other] Rimuovi anche i suoi { $count } torrent
    }
remove-also-torrents-keep-files =
    { $count ->
        [one] Rimuovi anche il suo torrent e mantieni i file
       *[other] Rimuovi anche i suoi { $count } torrent e mantieni i file
    }
remove-also-trash = Sposta anche { $where } nel cestino
remove-files-default-where = quello che hanno scaricato i torrent

## NotesSheet

notes-title = Note
notes-placeholder = A che punto sei, chi te l'ha consigliata, quale release scaricare
notes-over-limit = { $count } caratteri oltre il limite

## RecommendationCard

recommendation-card-available = Disponibile
recommendation-card-open-library = Apri { $title } nella tua libreria
recommendation-card-open-anilist = Apri { $title } su AniList

## SearchField

search-field-placeholder = Cerca titoli o cartelle
search-field-hint = / o Ctrl+K
search-field-clear = Cancella la ricerca

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent }%
recommended-hover-hidden-tags =
    { $count ->
        [one] Corrisponde a un tag nascosto che ti piace
       *[other] Corrisponde a { $count } tag nascosti che ti piacciono
    }
recommended-hover-because = Perché hai visto

## PersonCard

person-card-unknown = Sconosciuto
person-card-role-main = Principale
person-card-role-supporting = Secondario
person-card-role-background = Comparsa
person-card-the-character = il personaggio
person-card-open = Apri { $name } su AniList

## StatusDot

status-dot-on-list = Nella tua lista: { $status }

## TrackerNudge

tracker-nudge-title = Segna gli episodi nella tua lista di anime mentre guardi
tracker-nudge-connect-anilist = Collega AniList
tracker-nudge-connect-mal = Collega MyAnimeList
tracker-nudge-not-now = Non ora

## RecommendedCard

recommended-card-spoken = { $title }, { $percent } per cento per te
recommended-card-forecast = { $percent }%
recommended-card-in-library = In libreria

## InlineConfirm

inline-confirm-keep = Tieni

## Tokens

tokens-cube-watched-tracked = Visto, tracciato online
    .inline = visto, tracciato online
tokens-cube-watched-here = Visto qui, non ancora tracciato
    .inline = visto qui, non ancora tracciato
tokens-cube-on-disk = Su disco
    .inline = su disco
tokens-cube-downloading = In download
    .inline = in download
tokens-cube-missing = Mancante
    .inline = mancante
tokens-cube-error = Errore
    .inline = errore
tokens-cube-not-downloaded = Non scaricato
    .inline = non scaricato
tokens-cube-not-aired = Non ancora in onda
    .inline = non ancora in onda
tokens-cube-available = Disponibile
    .inline = disponibile
tokens-cube-picked = Scelto da scaricare
    .inline = scelto da scaricare
tokens-cube-already-on-disk = Già su disco
    .inline = già su disco
tokens-cube-no-release = Nessuna release
    .inline = nessuna release

## Card

card-not-interested = Non mi interessa
card-no-poster = Nessuna locandina
card-tag-new = Nuovo
card-tag-downloading = In download
card-tag-hidden = Nascosto
place-on-host = Su { $device }
place-also-on-host = Anche su { $device }
place-on-hosts = Su { $count } computer
place-also-on-hosts = Anche su { $count } computer
downloads-target = Scarica su
downloads-target-here = Questo dispositivo
frame-send-to-host = Invia a { $device }
frame-sending-to-host = Invio a { $device }
frame-sent-to-host = { $device } ha i tuoi progressi
frame-sent-to-host-copied = { $device } ha l'episodio e i tuoi progressi
send-to-host-title = Invia { $episode } a { $device }
send-to-host-progress = I tuoi progressi
send-to-host-copy = Copia il file
send-to-host-send = Invia
card-watched-of = { $watched } di { $total }
card-watched-of-estimate = { $watched } di { $total }+
card-watched = { $watched } visti
card-files =
    { $count ->
        [one] { $count } file
       *[other] { $count } file
    }
card-predicted = previsto { $time }
card-countdown-days = { $days } g { $hours } h
card-countdown-hours = { $hours } h { $minutes } m
card-countdown-minutes = { $minutes } m
card-season-span = S{ $season } { $span }
card-episode-next = Prossimo: episodio { $number }

## PagePlaceholder

page-placeholder-coming-soon = In arrivo

## ErrorLine

error-line-hide-details = Nascondi dettagli
error-line-details = Dettagli
error-line-details-tip = Mostra cosa è andato storto, parola per parola, e copialo
error-line-copied = Copiato.

## Letture (apps/desktop/src/format.rs): orari, conti alla rovescia e durate

fmt-just-now = proprio ora
fmt-now = ora
fmt-ago = { $span } fa
fmt-in = tra { $span }
fmt-seconds-short = { $n } s
fmt-minutes-short = { $n } min
fmt-hours-short = { $n } h
fmt-days-short = { $n } g
fmt-months-short =
    { $n ->
        [one] { $n } mese
       *[other] { $n } mesi
    }
fmt-years-short =
    { $n ->
        [one] { $n } anno
       *[other] { $n } anni
    }
fmt-years-months-short = { $years } a { $months } m
fmt-countdown-days = { $d } g { $h } h { $m } m
fmt-countdown-hours = { $h } h { $m } m
fmt-countdown-days-seconds = { $d } g { $h } h { $m } m { $s } s
fmt-countdown-hours-seconds = { $h } h { $m } m { $s } s
fmt-countdown-minutes-seconds = { $m } m { $s } s
fmt-runtime-minutes = { $m } min
fmt-runtime-hours = { $h } h
fmt-runtime-hours-minutes = { $h } h { $m } min
fmt-episode = Episodio
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = Episodi da { $first } a { $through }

## apps/desktop/src/problem.rs: ogni errore di chiamata detto a parole, cosa è successo e cosa fare

problem-report = Riprova. Se continua a succedere, segnalalo dal registro attività.
problem-try-later = Riprova più tardi.
problem-torrent-unreachable = Il client torrent non ha risposto.
problem-torrent-unauthorized = Il client torrent ha rifiutato l'accesso.
problem-torrent-not-running = Il client torrent non è attivo.
problem-torrent-missing = Il client torrent non è installato.
problem-torrent-failed = Il client torrent non è riuscito a farlo.
problem-downloads-unreachable-next = Controlla che sia in esecuzione e che il suo indirizzo sia corretto in Impostazioni > Download.
problem-downloads-unauthorized-next = Controlla nome utente e password in Impostazioni > Download.
problem-downloads-not-running-next = Avvialo da Impostazioni > Download.
problem-downloads-missing-next = Apri Impostazioni > Download per configurarlo.
problem-trash = { -app-name } non è riuscito a spostare i file nel cestino.
problem-trash-next = Controlla che i file siano tuoi e che il disco non sia di sola lettura.
problem-source-list = Quell'elenco di fonti non ha funzionato.
problem-source-list-next = Controlla il suo indirizzo in Impostazioni > Download > Elenchi di fonti.
problem-remote-unreachable = { $name } non ha risposto.
problem-remote-unreachable-next = Il sito potrebbe essere giù. Riprova più tardi, o cerca su un'altra fonte.
problem-remote-unauthorized = { $name } ha rifiutato la chiave.
problem-remote-unauthorized-next = Aggiorna la sua chiave in Impostazioni > Download > Elenchi di fonti.
problem-remote-failed = { $name } non è riuscito a farlo.
problem-remote-failed-next = Riprova più tardi, o cerca su un'altra fonte.
problem-provider-sign-in = { $name } ha rifiutato l'accesso di { -app-name }.
problem-provider-sign-in-next = Ricollegalo in Impostazioni > Account.
problem-provider-turned-away = { $name } ha negato l'accesso a { -app-name }.
problem-provider-busy = { $name } è occupato in questo momento.
problem-provider-busy-next = Aspetta un minuto, poi riprova.
problem-provider-no-answer = { $name } non ha risposto.
problem-provider-no-answer-next = Controlla la connessione a internet, poi riprova.
problem-provider-trouble = { $name } ha dei problemi in questo momento.
problem-provider-trouble-next = Riprova tra qualche minuto.
problem-provider-rejected = { $name } non l'ha accettato.
problem-not-found = { -app-name } non lo trova più.
problem-not-found-next = Potrebbe essere stato rimosso. Prova a ricaricare la pagina.
problem-invalid-next = Controlla e riprova.
problem-unavailable = Quella cartella non è raggiungibile in questo momento.
problem-unavailable-next = Collega il suo disco o controlla la cartella in Impostazioni > Libreria.
problem-not-connected = { $tracker } non è collegato.
problem-not-connected-next = Collegalo in Impostazioni > Account.
problem-io = { -app-name } non è riuscito a leggere o scrivere un file.
problem-io-next = Controlla che il disco abbia spazio e che la cartella sia tua, poi riprova.
problem-storage = { -app-name } non è riuscito a salvare la tua libreria.
problem-storage-next = Controlla che il disco abbia spazio, poi riprova.
problem-keyring = L'archivio password di sistema non ha risposto.
problem-keyring-next = Sblocca il portachiavi del desktop, poi riprova.
problem-unsupported = { -app-name } non può ancora farlo qui.
problem-version = Questo backup viene da un { -app-name } più recente.
problem-version-next = Aggiorna { -app-name } in Impostazioni > Info, poi importalo di nuovo.
problem-internal = Qualcosa è andato storto dentro { -app-name }.
problem-downloading-next = Parte appena il download finisce.
problem-refused-hidden = Quella serie è nascosta.
problem-refused-hidden-next = Prima mostrala dalla sua pagina.
problem-refused-no-match = Quella serie non è ancora abbinata.
problem-refused-no-match-next = Prima abbinala in Info serie.
problem-refused-not-newer = La tua lista è già oltre questo episodio.
problem-refused-extra = Quel file è un extra, non un episodio.
problem-refused-unmatched = Quel file non è legato a un episodio.
problem-refused-unmatched-next = Correggilo dalla pagina della serie, in Correzioni.
problem-refused-on-disk = Quel file è solo su questo computer.

## apps/desktop/src/library_view.rs: titoli delle sezioni della libreria e il dato sotto ognuna

library-view-airing = In onda
library-view-no-date = Nessuna data
library-view-type-tv = TV
library-view-type-movies = Film
library-view-type-extras = OVA, ONA e speciali
library-view-type-music = Musica
library-view-type-unknown = Sconosciuto
library-view-no-genre = Non abbinate
library-view-state-caught-up = In pari
library-view-state-in-progress = In corso
library-view-state-not-started = Non iniziate
library-view-next-episode = Prossimo episodio tra { $span }
library-view-in-progress = { $count } in corso
library-view-not-started = { $count } non iniziate
library-view-all-watched = Tutti visti
library-view-on-disk =
    { $count ->
        [one] { $count } episodio
       *[other] { $count } episodi
    } su disco
library-view-dropped-on-disk =
    { $count ->
        [one] { $count } file
       *[other] { $count } file
    } ancora su disco

## apps/desktop/src/dbus/notify.rs: la notifica desktop per un nuovo episodio

notify-episode-out = È uscito l'episodio { $episode } di { $title }
notify-click-open = Clicca per aprirlo in { -app-name }
notify-click-get = Clicca per scaricare gli episodi in { -app-name }
notify-get-episodes = Scarica episodi

## apps/desktop/src/nowplaying.rs: la seconda riga di un widget multimediale durante un episodio

now-playing-show-episode = { $show }, { $episode }

## apps/desktop/src/dbus/inhibit.rs: perché lo schermo resta acceso

inhibit-reason = Riproduzione di un episodio

## apps/desktop/src/bridge/door.rs: perché un valore inviato da una pagina non si può usare

door-not-a-choice = { $value } non è una scelta valida
door-tokens-op-empty = un'op tokens richiede dei token
door-not-a-refine-op = { $value } non è un'op di restringimento
door-limit-too-low = deve essere almeno 1, ricevuto { $limit }
door-not-a-torrent-action = { $value } non è un'azione torrent

## apps/desktop/src/bridge/shell.rs: la cartella iniziale del primo avvio e l'avviso di aggiornamento

shell-starter-folder-failed = Impossibile creare { $folder }: { $error }
shell-update-gone = { -app-name } { $version } non è più disponibile
privacy-show-content = Mostra contenuto
privacy-blurred-content = Contenuto nascosto, clicca per mostrare
settings-privacy-title = Privacy
settings-privacy-mode = Sfoca dati personali
settings-find-privacy =
    .words = privacy modalità streamer sfoca nascondi dati personali email nome tailscale dispositivi ip mac indirizzo percorso registra
downloads-chip-client-private = Connesso
frame-about-episode = Info sull'episodio
frame-about-file = Info sul file
frame-about-film = Info sul film
about-episode-title = Titolo
about-episode-file-name = Nome file
about-episode-folder = Cartella
about-episode-size = Dimensione
about-episode-season = Stagione
about-episode-no-season = Nessuna
about-episode-episode = Episodio
about-episode-extra = Extra
about-episode-torrent = Torrent
settings-privacy-off = Visibile
settings-privacy-on = Sfocato

## Watch together (#846)

onboarding-step-together = Guarda insieme
onboarding-step-host = Host
onboarding-title-together = Guarda con gli amici
onboarding-title-host = Guarda sugli altri tuoi dispositivi
onboarding-body-together = Avvia una stanza dal lettore e condividi il suo codice. Ognuno riproduce la propria copia dell'episodio, mentre play, pausa e salti restano sincronizzati.
onboarding-ready-together = Guarda insieme
onboarding-ready-host = Host
onboarding-ready-host-on =
    { $count ->
        [0] Attivo, nessun altro dispositivo per ora
        [one] { $count } dispositivo può guardare
       *[other] { $count } dispositivi possono guardare
    }
onboarding-ready-host-pill = Attivo
tour-home-title = Home
tour-home-body = Il tuo punto di partenza. Riprendi da dove hai lasciato e guarda la tua libreria a colpo d'occhio.
tour-open-library-title = Apri la tua libreria
tour-open-library-body = Clicca su Libreria nella barra a sinistra per esplorare tutto ciò che hai nelle cartelle.
tour-library-tools-title = Filtra e ordina
tour-library-tools-body = Cerca nella tua libreria, filtra per stato di visione o ordina per titolo, voto e attività recente.
tour-open-airing-title = Controlla In onda ora
tour-open-airing-body = Clicca su In onda nella barra a sinistra per vedere il calendario di questa stagione.
tour-airing-title = In onda questa stagione
tour-airing-body = Esplora le serie in onda, i prossimi episodi e scegli le serie da seguire.
tour-open-downloads-title = Apri Download
tour-open-downloads-body = Clicca su Download nella barra a sinistra per gestire ricerche e iscrizioni.
tour-downloads-title = Download
tour-downloads-body = Cerca nelle tue fonti, segui le serie in onda per download automatici e controlla i trasferimenti attivi.
tour-together-title = Guarda insieme
tour-together-body = Avvia una stanza sincronizzata Guarda insieme o unisciti a quella di un amico quando vuoi.
tour-open-settings-title = Apri Impostazioni
tour-open-settings-body = Clicca su Impostazioni in fondo alla barra per personalizzare Anibeam.
tour-settings-appearance-title = Aspetto
tour-settings-appearance-body = Scegli il tema, la modalità scura o chiara, la densità e la lingua.
tour-settings-library-title = Cartelle della libreria
tour-settings-library-body = Aggiungi o rimuovi cartelle di anime e decidi come viene scansionata la libreria.
tour-settings-tracking-title = Monitoraggio
tour-settings-tracking-body = Collega AniList o MyAnimeList per sincronizzare automaticamente gli episodi visti.
tour-settings-plugins-title = Plugin
tour-settings-plugins-body = Estendi Anibeam con plugin opzionali quando vuoi. È tutto pronto per iniziare.
tour-click-hint = Clicca sul pulsante evidenziato (o premi Avanti)
tour-skip = Salta il tour
tour-next = Avanti
tour-done = Ho capito
settings-about-tour = Tour guidato
settings-about-run-tour = Fai il tour
onboarding-together-you = Tu
onboarding-together-code = Codice stanza
onboarding-together-episode = La tua serie, Episodio 3
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = Il tuo nome nelle stanze
onboarding-together-in-sync = Sincronizzati
onboarding-host-this-computer = Questo computer
onboarding-host-sharing = Condivisione via Tailscale
onboarding-host-sample-phone = Telefono
onboarding-host-sample-laptop = Portatile
onboarding-host-get-tailscale = Scarica Tailscale
rail-room = Guarda insieme (Ctrl+J)
rail-room-in = In una stanza Guarda insieme (Ctrl+J)
rail-join-room = Entra in stanza
rail-in-room = In una stanza
rail-support = Sostieni Anibeam
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = Guarda insieme
player-chrome-room = Stanza, { $count ->
    [one] 1 persona
   *[other] { $count } persone
}
player-chrome-back = Indietro
player-chrome-previous = Episodio precedente
player-chrome-no-previous = Nessun episodio precedente
player-chrome-no-next = Nessun episodio successivo
player-chrome-play = Riproduci
player-chrome-pause = Pausa
player-chrome-next = Episodio successivo
player-chrome-mute = Disattiva audio
player-chrome-unmute = Attiva audio
player-chrome-more = Altro
room-name-empty = Scrivi il nome che vedranno gli altri nella stanza.
room-name-bad = Quel nome non va bene. Usa da 1 a 32 caratteri.
room-error-not-found = Nessuna stanza ha quel codice. Controllalo con chi te l'ha mandato; la stanza potrebbe essere stata chiusa.
room-error-full = Quella stanza è piena. Le stanze accolgono 10 persone.
room-error-unreachable = Impossibile raggiungere il server delle stanze. Controlla la connessione e riprova.
room-error-refused = Il server delle stanze ha rifiutato la richiesta. Riprova tra un minuto.
room-error-proto = Quella stanza usa una versione più recente di Guarda insieme. Aggiorna { -app-name } per entrare.
room-error-not-in-room = Non sei più in quella stanza. Avviane o raggiungine un'altra.
room-error-bad-code = Un codice stanza ha 6 tra lettere e cifre, come K7QM2X.
room-error-bad-relay = Il server delle stanze in Impostazioni > Riproduzione non è un indirizzo web valido. Correggilo lì e riprova.
room-error-cannot-fetch = L'host non può condividere questo episodio adesso. Riprova quando torna nella stanza.
room-error-needs-episode = Quel server delle stanze vuole un episodio per avviare una stanza. Avviala dal lettore.
room-error-not-host = Solo l'host può cambiare chi controlla la riproduzione.
room-panel-title = Guarda insieme
room-panel-close = Chiudi
room-panel-reconnecting = Riconnessione
room-panel-name-label = Il tuo nome nelle stanze
room-panel-name-placeholder = Il tuo nome
room-panel-name-start = Avvia la stanza
room-panel-name-join = Entra nella stanza
room-panel-start = Avvia una stanza
room-panel-join-label = Codice stanza
room-panel-join = Entra
room-panel-code-label = Codice stanza
room-panel-show-code = Mostra codice stanza
room-panel-hide-code = Nascondi codice stanza
room-panel-copy = Copia link
room-panel-copy-code = Copia codice stanza
room-panel-qr-plain = Mostra codice QR semplice
room-panel-qr-soft = Mostra codice QR stilizzato
room-panel-link-copied = Link della stanza copiato
room-panel-code-copied = Codice stanza copiato
room-panel-watching = { $series }, { $episode }
room-panel-open-episode = Apri l'episodio
room-panel-people = { $count ->
    [one] 1 persona
   *[other] { $count } persone
}
room-panel-host = Host
room-panel-you = Tu
room-panel-ready = Pronto
room-panel-opening = Apertura
room-panel-missing = Non ce l'ha
room-panel-offset = Il tuo scarto
room-panel-offset-earlier = Mezzo secondo prima
room-panel-offset-later = Mezzo secondo dopo
room-panel-seconds = { $value } s
room-panel-suggested = Le intro suggeriscono { $offset }
room-panel-use-suggested = Usalo
room-panel-leave = Esci dalla stanza
room-panel-paste = Incolla ed entra
room-panel-paste-none = Nessun codice stanza o link
room-panel-edit-name = Cambia il tuo nome
room-panel-leave-question = Se esci e torni, non sarai più l'host
room-panel-leave-confirm = Esci
room-panel-leave-stay = Resta
room-panel-remove = Rimuovi dalla stanza
room-panel-remove-question = Rimuovere { $name }?
room-panel-get-media = Ottieni episodio
room-panel-downloading = Download in corso
room-panel-asking = Chiedo all'host
room-panel-searching = Ricerca
room-panel-failed = Non ottenuto
room-panel-percent = { $percent }%
room-panel-left = { $time } rimanenti
room-panel-route-swarm = Torrent dell'host
room-panel-route-sources = Proprie fonti
room-panel-route-seed = Seed dell'host
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }, { $left }
room-panel-peers =
    { $count ->
        [one] { $count } peer, { $seeds } in seed
       *[other] { $count } peer, { $seeds } in seed
    }
room-panel-nothing-picked = Ancora niente selezionato
room-panel-this-episode = Questo episodio
room-panel-whole-show = Tutta la serie
room-panel-next-one = E il prossimo
room-panel-next-three = E i prossimi tre
room-panel-after-this = E tutti dopo questo
room-panel-more-episodes = Altri episodi
room-panel-next-one-later = Prossimo episodio
room-panel-next-three-later = Prossimi tre
room-panel-after-this-later = Tutti dopo questo
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = { $ready } su { $total } pronti, { $percent }%
room-gate-start = Avvia comunque
room-gate-wait = Aspetta tutti
room-gate-waiting = In attesa di tutti
player-room-speed = La velocità segue la stanza
player-room-detach = Smetti di seguire la stanza
player-room-resync = Risincronizza
player-room-host-controls = Solo l'host controlla la riproduzione. Vai per conto tuo finché non risincronizzi.
settings-find-room-name =
    .words = guarda insieme stanza nome amici
settings-find-room-relay =
    .words = guarda insieme stanza relay server
key-help-key-ctrl-j = Ctrl+J
key-help-room = Guarda insieme
settings-playback-together = Guarda insieme
settings-playback-room-name = Il tuo nome nelle stanze Guarda insieme
settings-playback-room-name-placeholder = Il tuo nome
settings-playback-room-relay = Server delle stanze

## Pairing (#557)
pair-ask-wants = { $name } vuole abbinarsi
pair-ask-trust = Fidati
pair-ask-refuse = Rifiuta
pair-ask-waiting = In attesa di { $name }. Tocca Fidati lì.
pair-ask-paired = Abbinato a { $name }
settings-paired-title = Dispositivi abbinati
settings-paired-none = Nessun dispositivo abbinato
settings-paired-since = Abbinato dal { $date }
settings-paired-unpair = Dissocia
onboarding-step-devices = Dispositivi
onboarding-title-devices = Guarda sul tuo telefono
onboarding-devices-payoff = Tutta la tua libreria sul telefono, riprodotta da questo computer
onboarding-devices-paired = Abbinato a { $name }
onboarding-devices-share = Condividi con i miei dispositivi
onboarding-devices-step-open = Sul telefono, apri Anibeam e vai su Altro, poi Computer.
onboarding-devices-step-pair = Inserisci lì l'indirizzo di questo computer e tocca Abbina.
onboarding-devices-step-trust = Controlla che entrambi mostrino lo stesso codice, poi tocca Fidati su entrambi.
onboarding-devices-your-phone = Il tuo telefono
onboarding-ready-devices = Dispositivi
onboarding-ready-devices-as = Abbinato a { $name }.
# Experimental section: profiles (#1785)
settings-section-experimental = Sperimentale
settings-about-experimental = Funzioni sperimentali
settings-experimental-profiles = Profili
settings-experimental-profile-devices =
    { $count ->
        [0] Nessun dispositivo
        [one] { $count } dispositivo
       *[other] { $count } dispositivi
    }
settings-experimental-profile-no-trackers = Nessun tracker
settings-experimental-owner = Questo computer appartiene a
settings-experimental-owner-nobody = Nessuno selezionato
settings-find-experimental =
    .words = sperimentale profili persone

usage-bar-legend = { $label } { $value }
