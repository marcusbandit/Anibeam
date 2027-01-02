# nl translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = Start
nav-library = Bibliotheek
nav-airing = Nu uitgezonden
nav-feed = Feed
nav-watching = Kijken
nav-stats = Stats
nav-metadata = Serie-info
nav-downloads = Downloads
nav-settings = Instellingen
nav-series = Serie
nav-player = Speler
# The control panel of a linked TV (#1977)
nav-cast = Casten
nav-show = Serie
nav-recommended = Aanbevolen

## StatusStrip

status-strip-errors = { $count ->
    [one] { $count } fout
   *[other] { $count } fouten
}

## ScanSummary

scan-summary-nothing = Nog niets te tonen
scan-summary-found = { $count ->
    [one] { $count } serie
   *[other] { $count } series
} gevonden, { $recognised } herkend
scan-summary-found-need = { $count ->
    [one] { $count } serie
   *[other] { $count } series
} gevonden, { $recognised } herkend, { $need } te koppelen
scan-summary-episodes = { $count ->
    [one] { $count } aflevering
   *[other] { $count } afleveringen
} op schijf.
scan-summary-episodes-watched = { $count ->
    [one] { $count } aflevering
   *[other] { $count } afleveringen
} op schijf, { $watched } al gekeken op { $tracker }.
scan-summary-title = Map toegevoegd
scan-summary-count-found = gevonden
scan-summary-count-recognised = herkend
scan-summary-count-need = te koppelen
scan-summary-later = Later
scan-summary-match = { $count } koppelen
scan-summary-open-library = Bibliotheek openen

## UpdateNotice

update-notice-check-failed = Anibeam kon niet op updates controleren. Controleer je internetverbinding en probeer het opnieuw.
update-notice-up-to-date = Anibeam is bijgewerkt
update-notice-downloading = Anibeam { $version } downloaden
update-notice-ready = Anibeam { $version } staat klaar
update-notice-failed = De update is mislukt
update-notice-on-aur = Anibeam { $version } staat in de AUR
update-notice-in-repo = Anibeam { $version } staat in de { $manager }-repo
update-notice-out = Anibeam { $version } is beschikbaar
update-notice-out-titled = Anibeam { $version } “{ $title }” is beschikbaar
update-notice-progress = { $percent }%, { $got } van { $total } MB
update-notice-from-source = Deze kopie is uit de broncode gebouwd: pull en bouw opnieuw
update-notice-no-download = Geen download beschikbaar voor deze computer
update-notice-retry = Opnieuw
update-notice-update = Bijwerken
update-notice-restart = Herstarten
update-notice-copied = Gekopieerd
update-notice-copy = Kopieer
update-notice-release-page = Releasepagina
update-notice-later = Later

## WhatsNew

whats-new-title = Wat is nieuw
whats-new-got-it = Begrepen
whats-new-github = Volledige changelog op GitHub

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = d MMM HH:mm
activity-drawer-stage-library = Bibliotheek
activity-drawer-stage-metadata = Metadata
activity-drawer-stage-trackers = Trackers
activity-drawer-stage-franchise = Franchise
activity-drawer-stage-playback = Afspelen
activity-drawer-stage-store = Opslag
activity-drawer-stage-system = Systeem
activity-drawer-stage-downloads = Downloads
activity-drawer-level-info = Info
activity-drawer-level-warn = Waarschuwing
activity-drawer-level-error = Fout
activity-drawer-copied-line = Regel gekopieerd
activity-drawer-title = Activiteit
activity-drawer-copied = Gekopieerd
activity-drawer-copy = Kopieer
activity-drawer-clear-every = Alle regels wissen
activity-drawer-copy-tip = Klik om de regel te kopiëren
activity-drawer-fold = Inklappen
activity-drawer-empty-technical = Nog niets gelogd.
activity-drawer-empty = Nog niets te melden. De activiteit van Anibeam verschijnt hier.
activity-drawer-watched-one = Aflevering { $episode } gekeken
activity-drawer-watched-run = Afleveringen { $first } t/m { $last } gekeken
activity-drawer-watched-list = Afleveringen { $list } gekeken
activity-drawer-reached = Gekeken tot en met aflevering { $episode }
activity-drawer-moved = Naar { $list } gezet
activity-drawer-out = Aflevering { $episode } is uit
activity-drawer-yesterday = Gisteren
activity-drawer-log = Log

## ActivityColumn

activity-column-episode-run = Afleveringen { $first } t/m { $last }
activity-column-episode-list = Afleveringen { $list }
activity-column-downloads = { $count ->
    [one] { $count } download
   *[other] { $count } downloads
}
activity-column-batch = Batchdownload
activity-column-download = Download
activity-column-name-batch = { $title }, een batch
activity-column-name-episode = { $title }, aflevering { $number }
activity-column-title = Activiteit
activity-column-down = omlaag
activity-column-up = omhoog
activity-column-not-connected = { $client } is niet gekoppeld, dus Anibeam kan de downloads ervan niet tonen.
activity-column-connect-again = Opnieuw verbinden
activity-column-downloading = Nu aan het downloaden
activity-column-fewer = Minder
activity-column-more = En nog { $count }
activity-column-nothing-downloading = Er wordt niets gedownload.
activity-column-finished-today = Vandaag klaar
activity-column-today = Vandaag
activity-column-today-empty = Zoekopdrachten, downloads en nieuwe abonnementen verschijnen hier zodra ze gebeuren.
activity-column-stopping = Stoppen
activity-column-starting = Starten
activity-column-start-tip = Downloaden starten
activity-column-stop-tip = Downloaden stoppen; wat al gedownload is blijft bewaard
activity-column-cancelling = Annuleren
activity-column-cancel-all-tip = Deze downloads annuleren
activity-column-cancel-tip = Deze download annuleren
activity-column-size-of = { $got } van { $total }
activity-column-time-format = HH:mm
activity-column-left = nog { $time }
activity-column-waiting-peers = Wachten op peers
activity-column-episodes-done = { $count ->
    [one] { $done } van { $count } aflevering klaar
   *[other] { $done } van { $count } afleveringen klaar
}
activity-column-cube-skipped = Aflevering { $number }: overgeslagen
activity-column-cube-done = Aflevering { $number }: klaar
activity-column-cube-progress = Aflevering { $number }: { $percent }%

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = Klaar
frame-strip-progress = { $doing }, { $done } van { $total }
frame-strip-idle = Er loopt niets
frame-strip-time-format = HH:mm
frame-finish-sign-in = Rond eerst het inloggen bij { $tracker } af
frame-did-not-work = Dat werkte niet.
frame-could-not-open = Anibeam kon dat niet openen. Kopieer het en open het zelf.
frame-copy = Kopieer
frame-copied = Gekopieerd
frame-status-refused = { $tracker } weigerde de update
frame-status-refused-why = { $tracker } weigerde de update: { $why }
frame-lists-refused = Kon { $count ->
    [one] 1 serie
   *[other] { $count } series
} niet naar { $tracker } verhuizen; zie het activiteitenlog
frame-lists-moved = { $count ->
    [one] 1 serie
   *[other] { $count } series
} naar { $tracker } verhuisd
frame-notes-refused = { $tracker } kon je notities niet opslaan
frame-notes-refused-why = { $tracker } kon je notities niet opslaan: { $why }
frame-notes-saved = Notities opgeslagen
frame-connected = Gekoppeld met { $tracker } als { $user }
frame-sign-in-stopped = Het inloggen bij { $tracker } stopte voordat het klaar was.
frame-toast-hide-details = Details verbergen
frame-toast-details = Details
frame-toast-details-tip = Toon letterlijk wat er misging, en kopieer het
frame-forward = Vooruit
frame-copy-magnet = Magnet kopiëren
frame-copy-link = Torrentlink kopiëren
frame-magnet-copied = Magnet gekopieerd
frame-link-copied = Link gekopieerd
frame-open-release-page = Releasepagina openen
frame-open-folder = Map openen
frame-copy-path = Pad kopiëren
frame-path-copied = Pad gekopieerd
frame-mark-unwatched = Vanaf hier als ongekeken markeren
frame-mark-watched = Tot hier als gekeken markeren
frame-copy-title = Titel kopiëren
frame-open-on-anilist = Openen op AniList
frame-list-home-online = Wijzig het op elke gekoppelde lijst
frame-list-home-unmatched = Bewaard op dit apparaat: geen tracker heeft deze serie
frame-list-home-not-carried = Bewaard op dit apparaat: je tracker heeft deze serie niet
frame-list-home-offline = Bewaard op dit apparaat tot je AniList of MyAnimeList koppelt
frame-moving-to = Naar { $list } zetten
frame-moved-to = Naar { $list } gezet
frame-plan-added = { $title } wordt aan je Gepland-lijst toegevoegd
frame-plan-listed = { $title } staat al op je lijst
frame-delete-watched = { $kind ->
    [film] Gekeken films wissen
   *[episode] Gekeken afleveringen wissen
}
frame-delete-all = { $count ->
    [one] { $kind ->
        [film] De film wissen
       *[episode] De aflevering wissen
    }
   *[other] { $kind ->
        [film] Alle { $count } films wissen
       *[episode] Alle { $count } afleveringen wissen
    }
}
frame-delete-all-unfollow =
    { $count ->
        [one] Wissen en stoppen met volgen
       *[other] Alles wissen en stoppen met volgen
    }
frame-series-gone = Die serie is weg
frame-delete-none-watched = Geen gekeken afleveringen van { $title } op schijf
frame-delete-none = Niets van { $title } op schijf
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] { $count ->
            [one] { $count } gekeken film
           *[other] { $count } gekeken films
        }
       *[episode] { $count ->
            [one] { $count } gekeken aflevering
           *[other] { $count } gekeken afleveringen
        }
    }
   *[no] { $kind ->
        [film] { $count ->
            [one] { $count } film
           *[other] { $count } films
        }
       *[episode] { $count ->
            [one] { $count } aflevering
           *[other] { $count } afleveringen
        }
    }
}
frame-delete-extras = { $count ->
    [one] { $count } extra
   *[other] { $count } extra's
}
frame-delete-and = { $first } en { $second }
frame-join-comma = { $first }, { $second }
frame-delete-heading = { $what } van { $title } wissen?
frame-delete-base = De bestanden en hun ondertitels worden naar de prullenbak verplaatst, dus je kunt ze daar terughalen. Hun torrents worden uit de torrentclient verwijderd, zodat ze opnieuw gedownload kunnen worden.
frame-delete-confirm = Naar prullenbak
frame-delete-unfollow-base =
    { $count ->
        [one] Het abonnement { $names } wordt ook verwijderd, zodat er geen nieuwe afleveringen meer worden gedownload.
       *[other] De abonnementen { $names } worden ook verwijderd, zodat er geen nieuwe afleveringen meer worden gedownload.
    }
frame-delete-unfollow-confirm = Wissen en stoppen met volgen
frame-delete-downloading =
    { $kind ->
        [film] De film is nog aan het downloaden. Die download stopt en het onvoltooide bestand wordt gewist.
       *[episode] { $count ->
                [one] Aflevering { $episodes } is nog aan het downloaden. Die download stopt en het onvoltooide bestand wordt gewist.
               *[other] Afleveringen { $episodes } zijn nog aan het downloaden. Die downloads stoppen en hun onvoltooide bestanden worden gewist.
            }
    }
frame-delete-done = { $what } van { $title } naar de prullenbak verplaatst
frame-delete-watched-done = { $count ->
    [one] { $count } aflevering
   *[other] { $count } afleveringen
}, { $size }, naar de prullenbak verplaatst
frame-delete-nothing = Niets te wissen
frame-fix-not-drafted = Hersteld, maar het issue kon niet worden opgesteld
frame-fix-agent = Hersteld. { $agent } kijkt ernaar, en het issue opent zodra het klaar is
frame-fix-opening = Hersteld. Het issue wordt geopend
frame-fix-not-saved = Kon het herstel niet opslaan: { $error }
frame-fix-undone = { $count ->
    [one] { $count } bestand wordt
   *[other] { $count } bestanden worden
} weer op naam gelezen
frame-fix-done = Hersteld hoe { $count ->
    [one] { $count } bestand wordt
   *[other] { $count } bestanden worden
} gelezen
frame-report-failed = Het issue kon niet worden opgesteld: { $error }
frame-report-untriaged = Het issue staat open in je browser, zonder triage. { $error }
frame-report-open = Het issue staat open in je browser, klaar om te versturen
frame-downloads-not-read = Niet gelezen.

## Main.qml
start-failed-title = Je bibliotheek is niet geopend
start-failed-locked = Anibeam mag niet naar zijn gegevensmap schrijven. Geef toestemming en probeer het opnieuw.
start-failed-full = De schijf is vol. Maak wat ruimte vrij en probeer het opnieuw.
start-failed-unreadable = { -app-name } kon zijn bibliotheek niet lezen. Probeer het opnieuw of meld de regel hieronder.
start-failed-retry = Opnieuw
start-failed-quit = Afsluiten
start-failed-copy = Kopieer

## HomePage

home-title = Start
home-ago-minutes = { $count } min geleden
home-ago-hours = { $count } u geleden
home-ago-days = { $count } d geleden
home-today = Vandaag
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = d MMM
home-day-date-format = ddd d MMM
home-time-format = HH:mm
home-day-time-format = ddd HH:mm
home-no-date-yet = Nog geen datum
home-unit-hours = u
home-unit-minutes = m
home-tile-season-span = S{ $season } { $span }
home-coming-up-title = Binnenkort
home-coming-feed = Feed
home-coming-airing = Nu uitgezonden
home-recently-aired = Recent uitgezonden
home-recently-aired-when = { $ago }, { $when }
home-recently-aired-meta = { $episode }, { $count } te kijken
home-next-up-at = Hierna, { $time }
home-unit-days-short = d
home-tile-estimated = geschat
home-tile-not-out = nog niet uit
home-tile-downloading = downloaden
home-out-not-downloaded = Nog niet gedownload
home-continue = Verder kijken
home-continue-fact = { $count } series bezig
home-on-hold = In de wacht
home-on-hold-fact = { $count } series om naar terug te keren
home-hero-open = { $title } openen
home-hero-min-left = nog { $count } min
home-hero-previous = Vorige serie
home-hero-next = Volgende serie
home-card-episode = Afl. { $number }
home-card-episode-season = S{ $season } afl. { $number }
home-card-episode-titled = { $episode }, { $title }
home-added = Recent toegevoegd
home-added-fact = { $count } series toegevoegd in de afgelopen 2 weken
home-recommended = Aanbevolen voor jou
home-recommended-scope = Aanbevolen uit
home-recommended-all = Alles
home-recommended-in-library = In bibliotheek
home-recommended-on-list = Op lijst
home-fresh = Begin iets nieuws
home-fresh-fact = { $count } series niet begonnen
home-failed-title = Start is niet geladen

## Onboarding

onboarding-language = Taal
onboarding-step-welcome = Welkom
onboarding-step-library = Je bibliotheek
onboarding-step-lists = Je lijst
onboarding-step-downloads = Downloads
onboarding-step-ready = Klaar
onboarding-group-setup = Introductie
onboarding-scan-reading = De map lezen
onboarding-scan-found =
    { $count ->
        [one] { $count } serie gevonden
       *[other] { $count } series gevonden
    }
onboarding-scan-starter-empty = Je nieuwe map is voorlopig leeg
onboarding-scan-no-video = Geen videobestanden gevonden. Controleer of je de juiste map hebt gekozen.
onboarding-scan-your-shows = je series
onboarding-scan-looking-up = { $what } opzoeken
onboarding-scan-looking-up-tally = { $what } opzoeken op de achtergrond, { $posters } van { $count } gevonden
onboarding-scan-posters = Posters ophalen
onboarding-scan-posters-tally = Posters ophalen op de achtergrond, { $posters } van { $count } gevonden
onboarding-scan-seasons = Verwante seizoenen zoeken
onboarding-scan-seasons-tally = Verwante seizoenen zoeken op de achtergrond, { $posters } van { $count } gevonden
onboarding-choose-folder = Kies je animemap
onboarding-step-later = Later
onboarding-skip-setup = Overslaan
onboarding-title-welcome = Welkom bij Anibeam
onboarding-title-library = Waar staat je anime?
onboarding-title-lists = Koppel je animelijst
onboarding-title-downloads = Zo werken downloads
onboarding-title-ready = Je bent klaar
onboarding-title-later = { $count ->
    [1] Klaar, nog 1 ding voor later
    [2] Klaar, nog 2 dingen voor later
    [3] Klaar, nog 3 dingen voor later
   *[other] Klaar, nog { $count } dingen voor later
}
onboarding-body-welcome = Anibeam houdt je anime op één plek. Het vindt de series op je schijf, speelt ze hier af en houdt AniList of MyAnimeList bij terwijl je kijkt.
onboarding-body-library = Kies de map waarin je je series bewaart. Elke submap wordt een serie met poster, afleveringen en kijkvoortgang. Anibeam leest je map alleen en verplaatst of hernoemt nooit bestanden.
onboarding-body-lists = Log één keer in en elke aflevering die je afkijkt wordt vanzelf op je lijst gemarkeerd. Inloggen gebeurt in je browser, dus Anibeam ziet je wachtwoord nooit.
onboarding-body-downloads = Volg een serie op de pagina Downloads en nieuwe afleveringen worden in je bibliotheek gedownload zodra ze uitkomen. Daarvoor zijn twee dingen nodig: een bron om te doorzoeken en een torrentclient om mee te downloaden.
onboarding-skip-step = Nu overslaan
onboarding-get-started = Aan de slag
onboarding-open-app = Anibeam openen
onboarding-continue = Verder
onboarding-payoff-library = Je bibliotheek
onboarding-payoff-plays = Ingebouwde speler
onboarding-payoff-list = Je lijst, gesynct
onboarding-payoff-episodes = Automatische downloads
onboarding-films-too = Een map met films werkt ook: noem hem Movies.
onboarding-choose-folder-button = Map kiezen
onboarding-no-folder = Ik heb nog geen map
onboarding-starter-where = Maakt een map Anime in { $dir } en voegt die toe.
onboarding-add-another = Nog een map toevoegen
onboarding-shelf-more = meer
onboarding-preview-show = Je serie
onboarding-preview-finished = Aflevering 3 hier afgekeken
onboarding-preview-on-list = Op je lijst: 3 gekeken
onboarding-search-title = Downloadbronnen
onboarding-search-tab-rss = RSS-zoekfeed
onboarding-search-tab-list = Bronlijst
onboarding-search-rss-added = { $name } toegevoegd als zoekfeed.
onboarding-search-terms-note = Voorwaarden: Anibeam bevat geen bronnen
onboarding-search-ready = { $count ->
    [one] { $count } bron klaar om te doorzoeken.
   *[other] { $count } bronnen klaar om te doorzoeken.
}
onboarding-pipe-source = Bronfeed
onboarding-pipe-client-auto = Ingebouwde client
onboarding-pipe-client-existing = Je qBittorrent
onboarding-pipe-client-none = Alleen lokale bibliotheek
onboarding-pipe-library = Je bibliotheek
onboarding-fetch-title = Torrentclient
onboarding-fetch-auto = Laat Anibeam het regelen
onboarding-fetch-recommended = Aanbevolen
onboarding-fetch-existing = Ik gebruik al qBittorrent
onboarding-fetch-none = Ik heb mijn eigen bestanden
onboarding-ready-library = Bibliotheek
onboarding-ready-library-series = { $count ->
    [one] { $count } map
   *[other] { $count } mappen
}, { $series } series tot nu toe
onboarding-ready-library-empty = { $count ->
    [one] { $count } map
   *[other] { $count } mappen
}, voorlopig leeg
onboarding-ready-library-scanning = { $count ->
    [one] { $count } map
   *[other] { $count } mappen
}, scannen
onboarding-ready-lists = Je lijst
onboarding-ready-lists-as = { $tracker }, als { $user }
onboarding-ready-downloads = Downloads
onboarding-ready-downloads-sources = { $sources ->
    [0] Nog geen bronnen
    [one] { $sources } bron
   *[other] { $sources } bronnen
}
onboarding-ready-downloads-opens = Downloadinstellingen openen hierna
onboarding-ready-set-up = Nu instellen

## Rail.qml

rail-home = Start
rail-library = Bibliotheek
rail-airing = Uitzending
rail-downloads = Downloads
rail-settings = Instellingen
rail-downloads-complete =
    { $count ->
        [one] Downloads: { $count } abonnement is compleet
       *[other] Downloads: { $count } abonnementen zijn compleet
    }
rail-settings-note = Instellingen: { $note }

## FixSheet.qml

fix-kind-episode = Aflevering
fix-kind-opening = Opening
fix-kind-ending = Ending
fix-kind-preview = Preview
fix-kind-special = Special
fix-kind-other = Overig
fix-reads-season-episode = Seizoen { $season } aflevering { $number }
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name } kon de correcties niet starten. Druk op Toepassen om het opnieuw te proberen.
fix-title = Corrigeer hoe bestanden worden gelezen
fix-rescan = Map opnieuw scannen
fix-rescan-started = De map wordt opnieuw gelezen
fix-filled-in = Ingevuld
fix-fill-in = Invullen
fix-column-file = Bestand
fix-column-reads-as = Gelezen als
fix-column-should-be = Moet zijn
fix-fixed = Gecorrigeerd
fix-number-placeholder = Nr.
fix-index-placeholder = Geen
fix-keep = Correctie houden
fix-leave-as-read = Laat dit bestand zoals het gelezen wordt
fix-read-by-name = Lees dit bestand weer op naam
fix-report = Openbaar issue melden op GitHub
fix-close-unapplied =
    { $count ->
        [one] Sluiten zonder { $count } correctie toe te passen?
       *[other] Sluiten zonder { $count } correcties toe te passen?
    }
fix-number-invalid = Een rood getal moet eerst worden gecorrigeerd
fix-close-anyway = Toch sluiten
fix-keep-editing = Verder bewerken
fix-apply-count =
    { $count ->
        [one] { $count } correctie toepassen
       *[other] { $count } correcties toepassen
    }

## MatchPanel.qml

match-matched-to = Gekoppeld aan { $title }
match-applied = Koppeling toegepast
match-found-tvmaze = Serie gevonden op TVmaze
match-found-tmdb = Gevonden op TMDB
match-found-anilist = Gevonden op AniList
match-found-anilist-season = Gevonden op AniList, seizoen { $season }
match-found-mal = Gevonden op MyAnimeList
match-sites-and = { $first } en { $next }
match-matched-on = Gekoppeld op { $sites }
match-provider-silent = { $provider } reageerde niet
match-title-walk = Koppelen, { $walk }
match-title = Koppelen
match-skip = Overslaan
match-refresh-info = Info vernieuwen
match-refreshing = { $title } vernieuwen
match-clear-confirm = Wissen: verwijdert de koppeling en het ingestelde aantal afleveringen
match-clear = Koppeling wissen
match-cleared = Koppeling gewist
match-search-placeholder = Zoek op { $provider }
match-link-tvmaze = Plak een TVmaze- of IMDb-link
match-link-tmdb = Plak een TMDB- of IMDb-link
match-link-anilist = Plak een AniList- of MyAnimeList-link
match-look-up = Opzoeken
match-searching = { $provider } doorzoeken
match-type-more = Typ minstens twee letters om op { $provider } te zoeken.
match-no-results = Geen titels gevonden op { $provider }.
watching-on-disk = Op schijf
watching-on-anilist = Op AniList
watching-not-in-library = Niet in de bibliotheek
watching-anilist-updated = AniList bijgewerkt { $when }
watching-airing = Loopt
watching-next-in = Volgende: { $title } over { $wait }
watching-episodes-waiting = Afleveringen wachten
watching-up-to-date = Bij
watching-anilist-only = Alleen op AniList
watching-summary-waiting =
    { $count ->
        [one] { $count } serie heeft afleveringen die wachten.
       *[other] { $count } series hebben afleveringen die wachten.
    }
watching-caught-up = Helemaal bij.
watching-start-watching = Begin met kijken
watching-play-next = Volgende afspelen
watching-open-on-anilist = Openen op AniList
watching-refreshing = Vernieuwen
watching-connect-title = AniList is niet gekoppeld
watching-connect-waiting = Wachten op de browser
watching-connect-anilist = AniList koppelen
watching-load-failed-title = De kijklijst is niet geladen
watching-planning-failed-title = De planlijst is niet geladen
watching-empty-title = Niets op je kijklijst
watching-open-anilist = AniList openen
watching-planning-on-disk = { $count } op schijf

## LibraryPage.qml

library-hidden =
    { $count ->
        [one] { $count } serie verborgen
       *[other] { $count } series verborgen
    }
library-hidden-sync-stops =
    { $count ->
        [one] { $count } serie verborgen, en de trackersync is gepauzeerd
       *[other] { $count } series verborgen, en de trackersync is gepauzeerd
    }
library-unhidden =
    { $count ->
        [one] { $count } serie terug, en synct weer
       *[other] { $count } series terug, en syncen weer
    }
library-undo = Ongedaan maken
library-clearing-score =
    { $count ->
        [one] De score van { $count } serie wissen
       *[other] De score van { $count } series wissen
    }
library-rating =
    { $count ->
        [one] { $count } serie een { $score } geven
       *[other] { $count } series een { $score } geven
    }
library-moving =
    { $count ->
        [one] { $count } serie naar { $list } zetten
       *[other] { $count } series naar { $list } zetten
    }
library-rescanning =
    { $count ->
        [one] { $count } serie opnieuw scannen
       *[other] { $count } series opnieuw scannen
    }
library-finding-matches =
    { $count ->
        [one] Een koppeling zoeken voor { $count } serie
       *[other] Een koppeling zoeken voor { $count } series
    }
library-sort-last-viewed = Recent gekeken
library-sort-downloaded = Recent gedownload
library-sort-title = Titel
library-sort-progress = Voortgang
library-sort-average-score = Gemiddelde score
library-sort-my-score = Mijn score
library-dir-a-to-z = A tot Z
library-dir-z-to-a = Z tot A
library-dir-oldest = Oudste eerst
library-dir-newest = Nieuwste eerst
library-dir-least-watched = Minst gekeken eerst
library-dir-most-watched = Meest gekeken eerst
library-dir-lowest = Laagste eerst
library-dir-highest = Hoogste eerst
library-group-none = Niets
library-group-season = Seizoen
library-group-type = Type
library-group-genre = Genre
library-group-watch-state = Kijkstatus
library-empty-none = Je bibliotheek is leeg
library-empty-scanning = { $count ->
    [1] Zoeken naar video's in je map
   *[other] Zoeken naar video's in je mappen
}
library-empty-nothing = { $count ->
    [1] Nog geen video's in deze map
   *[other] Nog geen video's in deze mappen
}
library-empty-missing = { $count ->
    [1] Deze map is er niet
   *[other] Deze mappen zijn er niet
}
library-empty-guide = Aan de slag
library-empty-add-folder = Map toevoegen
library-empty-get = Iets zoeken om te kijken
library-empty-airing = Lopende series bekijken
library-empty-scan-again = Opnieuw scannen
library-empty-settings = Bibliotheekinstellingen
library-empty-pick-folder = Kies een map voor je bibliotheek
library-tab-all = Alles
library-tab-series = Series
library-tab-movies = Films
library-tab-watched = Gekeken
library-tab-hidden = Verborgen
library-tab-on-my-list = Op mijn lijst
library-tab-health = Bibliotheekstatus
library-tab-stats = Statistieken
library-tab-fix-matches = Koppelingen herstellen
library-count-movies =
    { $count ->
        [one] { $count } film
       *[other] { $count } films
    }
library-count-watched = { $count } gekeken
library-count-hidden = { $count } verborgen
library-count-series =
    { $count ->
        [one] { $count } serie
       *[other] { $count } series
    }
library-title = Bibliotheek
library-all-genres = Alle genres
library-all-library = Hele bibliotheek
library-search-placeholder = Zoek titels of mappen
library-sort = Sorteren
library-group = Groeperen
library-display = Weergave
library-grid-style = Rasterstijl
library-grid-compact = Compact
library-grid-comfortable = Ruim
library-franchises-together = Franchises samen
library-watched-shows = Gekeken series
library-franchise-releases =
    { $count ->
        [one] 1 uitgave
       *[other] { $count } uitgaven
    }
library-franchise-meta = Franchise
library-load-failed-title = De bibliotheek is niet geladen
library-no-matches = Geen resultaten voor "{ $query }"
library-none-in-genre =
    { $what ->
        [series] Geen series in { $genre } hier
        [films] Geen films in { $genre } hier
        [watched] Geen gekeken series in { $genre } hier
        [hidden] Geen verborgen series in { $genre } hier
       *[shows] Geen series in { $genre } hier
    }
library-none-here =
    { $what ->
        [series] Geen series hier
        [films] Geen films hier
        [watched] Geen gekeken series hier
        [hidden] Geen verborgen series hier
       *[shows] Geen series hier
    }
library-clear-search = Zoekopdracht wissen
library-show-all = Alles tonen
library-picked = { $count } geselecteerd
library-pick-all = Alles
library-pick-all-tip = Alle zichtbare kaarten selecteren (Ctrl+A)
library-unhide = Tonen
library-hide = Verbergen
library-rate = Score
library-rate-tip = Eén score voor elke geselecteerde serie, op alle gekoppelde trackers
library-needs-tracker = Vraagt om een gekoppelde tracker en een gekoppelde serie
library-move-to-list = Naar lijst
library-rescan = Opnieuw scannen
library-find-match = Koppeling zoeken
library-find-match-tip = Zoek een koppeling voor elke selectie zonder koppeling
library-all-matched = Elke geselecteerde serie is al gekoppeld

## MetadataPage.qml

metadata-title = Serie-info
metadata-filter-all = Alles { $count }
metadata-filter-series = Series { $count }
metadata-filter-films = Films { $count }
metadata-filter-missing = Eerder bijgehouden { $count }
metadata-scan-started = Scan gestart
metadata-sort-added = Toegevoegd
metadata-sort-season = Seizoen
metadata-sort-a-to-z = A tot Z
metadata-section-unmatched = Niet herkend
metadata-section-missing = Eerder bijgehouden
metadata-section-incomplete = Onvolledig
metadata-section-empty = Niet gedownload
metadata-section-airing = Loopt
metadata-section-complete = Compleet
metadata-no-info = Nog geen serie-info
metadata-state-aired = { $have } van { $aired } uit
metadata-state-of = { $have } van { $expected }
metadata-state-of-extra = { $have } van { $expected } +{ $extra }
metadata-detail-none-aired = Geen van de { $aired } uitgezonden afleveringen staat op schijf
metadata-detail-aired = { $have } van { $aired } uitgezonden op schijf
metadata-detail-aired-missing = { $have } van { $aired } uitgezonden op schijf, { $missing } ontbreken
metadata-detail-none = Geen van de { $expected } afleveringen staat op schijf
metadata-detail-missing = { $have } van { $expected } op schijf, { $missing } ontbreken
metadata-walk-position = { $at } van { $total }
metadata-walk-done = Dat was de laatste
metadata-walk-left =
    { $count ->
        [one] Nog 1 onder Niet herkend
       *[other] Nog { $count } onder Niet herkend
    }
metadata-next-in = Volgende over { $wait }
metadata-files-of = { $have } van { $expected }
metadata-files-on-disk = Bestanden op schijf
metadata-forgot = { $title } vergeten
metadata-refreshed-failed = { $refreshed } vernieuwd, { $failed } konden niet worden vernieuwd
metadata-refreshed =
    { $count ->
        [one] { $count } serie vernieuwd
       *[other] { $count } series vernieuwd
    }
metadata-found =
    { $count ->
        [one] { $count } serie gevonden
       *[other] { $count } series gevonden
    }
metadata-found-some-left =
    { $count ->
        [one] { $count } serie gevonden, { $unmatched } nog niet herkend
       *[other] { $count } series gevonden, { $unmatched } nog niet herkend
    }
metadata-found-nothing = Niets nieuws gevonden, { $unmatched } nog niet herkend
metadata-all-recognised = Elke serie is herkend
metadata-count =
    { $count ->
        [one] { $count } serie
       *[other] { $count } series
    }
metadata-search-placeholder = Titels filteren
metadata-find-rest = Zoek de rest
metadata-find-rest-started = De mappen opzoeken die Anibeam nog niet kent
metadata-find-rest-tip = Zoekt elke map zonder koppeling op bij de metadatasites, in de volgorde uit Instellingen
metadata-refresh-all = Alles vernieuwen
metadata-refresh-all-started = Info van elke serie bijwerken
metadata-refresh-all-tip = Haalt de metadata van elke herkende serie opnieuw op
metadata-crawling = Franchiselinks zoeken
metadata-crawl-progress = { $done } van { $total }
metadata-load-failed-title = Serie-info is niet geladen
metadata-empty-scanned-title = Nog niets gevonden in je mappen
metadata-no-matches = Geen resultaten voor "{ $query }"
metadata-nothing-under =
    { $filter ->
        [Series] Niets onder Series
        [Movies] Niets onder Films
        [MissingFiles] Niets onder Ontbreekt
       *[other] Niets onder { $filter }
    }
metadata-scan-all = Alles scannen
metadata-add-folder = Map toevoegen
metadata-clear-search = Zoekopdracht wissen
metadata-show-all = Alles tonen
metadata-refreshing = { $title } vernieuwen
metadata-refresh-tip = Haal de info van deze serie opnieuw op
metadata-forget-armed = Weghalen
metadata-forget-confirm-tip = Klik nogmaals om deze serie en de kijkgeschiedenis uit Anibeam te halen
metadata-forget-tip = De map staat niet meer op de schijf: verwijder deze serie en de geschiedenis uit Anibeam

## AiringPage.qml

airing-title = Nu uitgezonden
airing-sort-popular = Populariteit
airing-sort-score = Score
airing-sort-trending = Trending
airing-sort-favourites = Favorieten
airing-sort-soonest = Volgende aflevering
airing-sort-aired = Uitgezonden afleveringen
airing-sort-episodes = Aantal afleveringen
airing-sort-start = Startdatum
airing-sort-duration = Afleveringsduur
airing-sort-title = Titel
airing-dir-most-popular = Populairste eerst
airing-dir-least-popular = Minst populair eerst
airing-dir-lowest = Laagste eerst
airing-dir-highest = Hoogste eerst
airing-dir-least-trending = Minst trending eerst
airing-dir-most-trending = Meest trending eerst
airing-dir-fewest = Minste eerst
airing-dir-most = Meeste eerst
airing-dir-soonest = Eerstvolgende eerst
airing-dir-latest = Laatste eerst
airing-dir-oldest = Oudste eerst
airing-dir-newest = Nieuwste eerst
airing-dir-shortest = Kortste eerst
airing-dir-longest = Langste eerst
airing-dir-a-to-z = A tot Z
airing-dir-z-to-a = Z tot A
airing-season =
    { $season ->
        [Winter] Winter { $year }
        [Spring] Lente { $year }
        [Summer] Zomer { $year }
        [Fall] Herfst { $year }
       *[other] { $season } { $year }
    }
airing-ago-minutes = { $minutes } min geleden
airing-ago-hours = { $hours } u geleden
airing-ago-days = { $days } d geleden
airing-episode-out = { $episode } uit { $ago }
airing-no-date = Nog geen datum
airing-in-library = In bibliotheek
airing-out-today =
    { $count ->
        [one] { $count } aflevering vandaag uit
       *[other] { $count } afleveringen vandaag uit
    }
airing-dismissed-one = { $title } verschijnt hier niet meer
airing-dismissed =
    { $count ->
        [one] { $count } serie verschijnt hier niet meer
       *[other] { $count } series verschijnen hier niet meer
    }
airing-planned-already-one = { $title } staat al op je lijst
airing-planned-already-all = Ze staan al allemaal op je lijst
airing-planned =
    { $count ->
        [one] { $count } serie wordt aan je Gepland-lijst toegevoegd
       *[other] { $count } series worden aan je Gepland-lijst toegevoegd
    }
airing-planned-some-already =
    { $count ->
        [one] { $count } serie wordt aan je Gepland-lijst toegevoegd ({ $already } stonden er al op)
       *[other] { $count } series worden aan je Gepland-lijst toegevoegd ({ $already } stonden er al op)
    }
airing-play-next = Volgende afspelen
airing-plan-to-watch = Later kijken
airing-get-more-episodes = Meer afleveringen ophalen
airing-get-episodes = Afleveringen ophalen
airing-open-on-anilist = Openen op AniList
airing-not-interested = Niet interessant
airing-not-interested-count = { $count } niet interessant
airing-not-interested-tip = Series die je als niet interessant hebt gemarkeerd, in Instellingen
airing-refreshing = Vernieuwen
airing-pick-season = Kies een ander seizoen
airing-filter-all = Alles
airing-filter-lists = Op mijn lijsten
airing-filter-library = In mijn bibliotheek
airing-hide-lists = Mijn lijsten verbergen
airing-hide-lists-tip = Laat de series op je AniList- of MAL-lijsten weg
airing-hide-library = Mijn bibliotheek verbergen
airing-hide-library-tip = Laat de series weg waarvan je afleveringen hebt
airing-out-now = Nu uit
airing-out-last-day =
    { $count ->
        [one] { $count } aflevering in de laatste 24 uur
       *[other] { $count } afleveringen in de laatste 24 uur
    }
airing-out-fewer = Minder
airing-out-all = Alle { $count }
airing-sort = Sorteren
airing-load-failed-title = AniList was niet bereikbaar
airing-reading-title = Lopende series laden
airing-nothing-now = Er loopt nu niets
airing-nothing-for = Niets op tv in { $season }
airing-nothing-read = Nog niets geladen
airing-hides-empty-title = Alles hier wordt door je filters verborgen
airing-lists-empty-title = Niets hier staat op je lijsten
airing-library-empty-title = Niets hier staat in je bibliotheek
airing-show-everything = Alles tonen
airing-picked = { $count } geselecteerd
airing-undo = Ongedaan maken
airing-season-name =
    { $season ->
        [Winter] Winter
        [Spring] Lente
        [Summer] Zomer
        [Fall] Herfst
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = ddd d MMM, HH:mm
episode-row-date-upcoming-format = ddd d MMM
episode-row-date-format = d MMM yyyy
episode-row-mark-unwatched-tip = { $state }. Klik om vanaf hier als ongekeken te markeren
episode-row-mark-watched-tip = { $state }. Klik om tot hier als gekeken te markeren
episode-row-next-up = Hierna
episode-row-versions =
    { $count ->
        [one] { $count } versie
       *[other] { $count } versies
    }
episode-row-versions-tip =
    { $count ->
        [one] Dezelfde aflevering uit { $count } release. Klik om te kiezen welke speelt
       *[other] Dezelfde aflevering uit { $count } releases. Klik om te kiezen welke speelt
    }
episode-row-downloading = Downloaden { $percent }%
episode-row-get = Aflevering ophalen
episode-row-predicted = Voorspeld
episode-row-extra = Extra
episode-row-resume = Hervat bij { $time }

## EpisodeCubes.qml

episode-cubes-one = Eén aflevering
episode-cubes-range =
    { $count ->
        [one] { $count } aflevering, { $first } t/m { $last }
       *[other] { $count } afleveringen, { $first } t/m { $last }
    }
episode-cubes-tip = Aflevering { $number }: { $state }

## EpisodesPane.qml

episodes-pane-extras =
    { $count ->
        [one] { $count } extra
       *[other] { $count } extra's
    }
episodes-pane-unmatched =
    { $count ->
        [one] { $count } ongekoppeld bestand
       *[other] { $count } ongekoppelde bestanden
    }
episodes-pane-on-disk = Op schijf
episodes-pane-not-on-disk = Niet op schijf
episodes-pane-season = S{ $season }
episodes-pane-get-tip = Aflevering { $number } ophalen
episodes-pane-none-on-disk = Geen afleveringen op schijf
episodes-pane-get-episodes = Afleveringen ophalen
episodes-pane-change-match = Koppeling wijzigen
episodes-pane-refreshing = { $title } vernieuwen

## ShowDetail.qml

show-detail-not-in-library = Deze map staat nog niet in de bibliotheek. Zodra een scan hem vindt, verschijnen hier de poster en afleveringen.
show-detail-film-on-disk = De film staat op schijf.
show-detail-film-not-on-disk = De film staat nog niet op schijf.
show-detail-complete-line = Uitzending afgelopen, en alle { $total } afleveringen zijn hier. Er komt niets meer bij, dus het abonnement heeft niets meer te doen.
show-detail-finished = Uitzending afgelopen.
show-detail-airing = Loopt.
show-detail-have-of-total = { $have } van { $total } afleveringen hier.
show-detail-have =
    { $count ->
        [one] { $count } aflevering hier.
       *[other] { $count } afleveringen hier.
    }
show-detail-next-predicted =
    { $count ->
        [one] { $span } wordt verwacht over { $wait }.
       *[other] { $span } worden verwacht over { $wait }.
    }
show-detail-next-airs =
    { $count ->
        [one] { $span } komt uit over { $wait }.
       *[other] { $span } komen uit over { $wait }.
    }
show-detail-missing =
    { $count ->
        [one] Aflevering { $list } is er niet.
       *[other] Afleveringen { $list } zijn er niet.
    }
show-detail-missing-more = Afleveringen { $list } en nog { $more } zijn er niet.
show-detail-downloaded = Gedownload
show-detail-downloading = Downloaden { $percent }%
show-detail-taken-adding = Genomen door de regel, toevoegen
show-detail-taken = Genomen door de regel
show-detail-left-out = Weggelaten door de regel
show-detail-subscribed-reading = Geabonneerd. qBittorrent leest de feed.
show-detail-taken-moving = De regel neemt { $taken } van de { $releases ->
        [one] { $releases } release
       *[other] { $releases } releases
    } in de feed; { $moving ->
        [one] { $moving } wordt
       *[other] { $moving } worden
    } hieronder gedownload.
show-detail-taken-held = De regel neemt { $taken } van de { $releases ->
        [one] { $releases } release
       *[other] { $releases } releases
    } in de feed; { $torrents ->
        [one] { $torrents } torrent staat
       *[other] { $torrents } torrents staan
    } in de client.
show-detail-taken-adding-line = De regel neemt { $taken } van de { $releases ->
        [one] { $releases } release
       *[other] { $releases } releases
    } in de feed; qBittorrent voegt { $taken ->
        [one] hem toe.
       *[other] ze toe.
    }
show-detail-feed-holds-nothing = De feed heeft nog geen releases. Passende releases worden vanzelf gedownload zodra ze verschijnen.
show-detail-nothing-fits = Nog niets in de feed past bij de regel. Passende releases worden vanzelf gedownload zodra ze verschijnen.
show-detail-complete = Compleet
show-detail-open-in-library = Openen in bibliotheek
show-detail-feed-finds-nothing = Deze feed vindt niets
show-detail-feed-empty-query = Hij zoekt op { $source } naar “{ $query }”, en dat gaf geen resultaten, dus niets nieuws kan bij de regel passen. Een kortere zoekopdracht geeft meestal wel resultaten; de weggelaten woorden kunnen in de regel blijven.
show-detail-feed-empty = Hij zoekt op { $source }, en dat gaf geen resultaten, dus niets nieuws kan bij de regel passen. Een kortere zoekopdracht geeft meestal wel resultaten; de weggelaten woorden kunnen in de regel blijven.
show-detail-feed-empty-earlier = qBittorrent toont nog wat een eerdere versie van deze feed vond.
show-detail-repairing = Herstellen
show-detail-repair = Herstel
show-detail-unsubscribe = Opzeggen
show-detail-remove-torrents =
    { $count ->
        [one] De torrent weghalen
       *[other] { $count } torrents weghalen
    }
show-detail-searches = Zoekt
show-detail-quoted = “{ $words }”
show-detail-whole-feed = de hele feed
show-detail-from = Van
show-detail-rule = Regel
show-detail-rule-unfollowable = Kan geen nieuwe afleveringen ophalen: de bron beantwoordt zoekopdrachten maar heeft geen feed
show-detail-rule-active = Actief
show-detail-keeps = Houdt
show-detail-keeps-value = releases met “{ $words }”
show-detail-drops = Laat weg
show-detail-drops-value = releases met { $words }
show-detail-or = { $first } of { $second }
show-detail-last-took = Laatst genomen
show-detail-saves-to = Opslaan in
show-detail-folder = Map
show-detail-in-the-feed = In de feed
show-detail-feed-reading = De feed lezen.
show-detail-feed-is-empty = De feed is leeg.
show-detail-read-again = Opnieuw lezen
show-detail-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeders
    }
show-detail-download = Download
show-detail-torrents = Torrents
show-detail-torrents-waiting = Wachten tot qBittorrent toevoegt wat de regel neemt.
show-detail-torrents-none = Geen torrents in de client voor deze map.
show-detail-episode-code = S{ $season }E{ $number }
show-detail-source-host = { $source } ({ $host })

## SeriesPage.qml

series-trackers-both = { $first } en { $second }
series-count-cleared = Aantal afleveringen gewist
series-count-set = Ingesteld op { $count } afleveringen
series-held-one-undated = Aflevering { $first } heeft nog geen datum
series-held-range-undated = Afleveringen { $first } t/m { $last } hebben nog geen datum
series-held-one-due = Aflevering { $first } verwacht in { $when }
series-held-range-due = Afleveringen { $first } t/m { $last } verwacht in { $when }
series-held-month-format = MMMM yyyy
series-fix-schedule = Afleveringen en data
series-fix-files = Bestanden
series-fix-rescan-folder = Map opnieuw scannen
series-fix-match = Koppelen
series-find-match = Koppeling zoeken
series-rescan-show = Serie opnieuw scannen
series-open-in-show-info = Openen in Serie-info
series-delete-done =
    { $kind ->
        [film] { $count ->
            [one] { $count } film naar de prullenbak verplaatst
           *[other] { $count } films naar de prullenbak verplaatst
        }
        [episode] { $count ->
            [one] { $count } aflevering naar de prullenbak verplaatst
           *[other] { $count } afleveringen naar de prullenbak verplaatst
        }
       *[file] { $count ->
            [one] { $count } bestand naar de prullenbak verplaatst
           *[other] { $count } bestanden naar de prullenbak verplaatst
        }
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] { $count ->
            [one] { $count } film naar de prullenbak op { $device } verplaatst
           *[other] { $count } films naar de prullenbak op { $device } verplaatst
        }
        [episode] { $count ->
            [one] { $count } aflevering naar de prullenbak op { $device } verplaatst
           *[other] { $count } afleveringen naar de prullenbak op { $device } verplaatst
        }
       *[file] { $count ->
            [one] { $count } bestand naar de prullenbak op { $device } verplaatst
           *[other] { $count } bestanden naar de prullenbak op { $device } verplaatst
        }
    }
series-delete-picked =
    { $kind ->
        [film] { $count ->
            [one] { $count } film geselecteerd.
           *[other] { $count } films geselecteerd.
        }
        [episode] { $count ->
            [one] { $count } aflevering geselecteerd.
           *[other] { $count } afleveringen geselecteerd.
        }
       *[file] { $count ->
            [one] { $count } bestand geselecteerd.
           *[other] { $count } bestanden geselecteerd.
        }
    }
series-delete-move-picked =
    { $kind ->
        [film] { $count ->
            [one] { $count } film naar de prullenbak
           *[other] { $count } films naar de prullenbak
        }
        [episode] { $count ->
            [one] { $count } aflevering naar de prullenbak
           *[other] { $count } afleveringen naar de prullenbak
        }
       *[file] { $count ->
            [one] { $count } bestand naar de prullenbak
           *[other] { $count } bestanden naar de prullenbak
        }
    }
series-delete-move-picked-on =
    { $kind ->
        [film] { $count ->
            [one] { $count } film naar de prullenbak op { $device }
           *[other] { $count } films naar de prullenbak op { $device }
        }
        [episode] { $count ->
            [one] { $count } aflevering naar de prullenbak op { $device }
           *[other] { $count } afleveringen naar de prullenbak op { $device }
        }
       *[file] { $count ->
            [one] { $count } bestand naar de prullenbak op { $device }
           *[other] { $count } bestanden naar de prullenbak op { $device }
        }
    }
series-delete-click = Klik op de bestanden om te wissen.
series-delete-move = Naar de prullenbak
series-delete-move-on = Naar de prullenbak op { $device }
series-pick-none = Niets selecteren
series-pick-all = Alles selecteren
series-rescan-started = Opnieuw scannen gestart
series-rated = Score { $score }
series-rated-cleared = Score gewist
series-score-not-saved = Kon de score niet opslaan.
series-still-downloading-plays = { $episode } wordt nog gedownload. Hij speelt af zodra de download klaar is.
series-open-downloads = Downloads openen
series-format-series = Serie
series-tracker-refused = { $tracker } weigerde de update
series-tracker-refused-why = { $tracker } weigerde de update: { $why }
series-tracker-check-accounts = { $list }. Controleer de verbinding in Instellingen > Accounts.
series-watched-up-to = Gekeken tot { $episode }
series-unwatched-from = Ongekeken vanaf { $episode }
series-undo = Ongedaan maken
series-play-downloading = Aflevering { $number } downloaden
series-play-downloading-unnumbered = Aflevering downloaden
series-play-continue = Verder kijken
series-play-again = Opnieuw kijken
series-play-continue-episode = Verder met aflevering { $number }
series-play-next-season = Verder naar het volgende seizoen
series-play-again-from = Opnieuw kijken vanaf aflevering { $number }
series-play-episode = Speel aflevering { $number }
series-stop-rewatching = Stoppen met herkijken
series-page-not-tracked = Niet bijgehouden
series-not-tracked-on-disk =
    { $count ->
        [one] Niet bijgehouden, { $count } aflevering op schijf
       *[other] Niet bijgehouden, { $count } afleveringen op schijf
    }
series-watched = { $count } gekeken
series-watched-of = { $watched } van { $total } gekeken
series-watched-of-estimate = { $watched } van { $total }+ gekeken
series-facts-episodes-estimate =
    { $count ->
        [one] { $count } aflevering+
       *[other] { $count } afleveringen+
    }
series-facts-each = { $runtime } per stuk
series-facts-on-disk = { $count } op schijf
series-facts-details = Details
series-facts-hide-details = Details verbergen
series-next = Volgende: { $episode }
series-episodes-downloading =
    { $count ->
        [one] { $count } aflevering wordt gedownload
       *[other] { $count } afleveringen worden gedownload
    }
series-all-watched = Alles gekeken
series-no-poster = Geen poster
series-next-season-span = S{ $season } { $span }
series-next-predicted = { $span } verwacht op { $date }, over { $wait }
series-next-date-format = ddd d MMM
series-next-airs =
    { $count ->
        [one] { $span } komt uit over { $wait }
       *[other] { $span } komen uit over { $wait }
    }
series-downloading-episodes =
    { $count ->
        [one] { $count } aflevering downloaden
       *[other] { $count } afleveringen downloaden
    }
series-downloading-film = Downloaden
series-count-season-ends = Seizoen { $season } eindigt bij aflevering { $number }
series-count-ends = Eindigt bij aflevering { $number }
series-count-gave-way = Je stelde { $count } afleveringen in, en dat geldt niet meer
series-count-set-by-you = { $line }, door jou ingesteld
series-change = Wijzigen
series-get-episodes = Afleveringen ophalen
series-your-score = Jouw score { $score }
series-rate = Score
series-page-average-score = Gemiddelde score { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = { $votes } stemmen
series-page-mal = MyAnimeList { $score }
series-add-to-list = Op een lijst zetten
series-page-rewatched =
    { $count ->
        [one] { $count } keer herkeken
       *[other] { $count } keer herkeken
    }
series-your-notes = Je notities
series-studio = Studio
series-open-anilist = Openen op AniList
series-open-mal = Openen op MyAnimeList
series-add-notes = Notitie maken
series-unhide = Tonen
series-show-title-text = Toon de titel als tekst
series-show-logo = Toon het logo
series-hide = Verbergen
series-hidden-toast = { $title } is hier verborgen, en Anibeam synct hem niet meer met AniList en MyAnimeList
series-unhidden-toast = { $title } is terug, en synct weer
series-quick-fix = Snel corrigeren
series-film = Film
series-film-watched = Gezien
series-film-not-started = Nog niet gezien
series-film-mark-watched = Markeren als gezien
series-film-mark-unwatched = Markeren als niet gezien
series-episodes = Afleveringen
series-extras = Openings, endings en meer
series-extras-openings = Openings
series-extras-endings = Endings
series-extras-previews = Previews en trailers
series-extras-specials = Specials
series-extras-other = Overig
series-extras-group = { $kind }, { $count }
series-extra-files = Extra bestanden
series-synopsis = Samenvatting
series-other-titles = Andere titels
series-less = Minder
series-more = Meer
series-match = Koppelen
series-naming-title = Namen die passen
series-fix-how-files-read = Corrigeer hoe bestanden worden gelezen
series-characters = Personages
series-related-filling = Wordt nog aangevuld vanuit AniList.
series-stills-hide = Miniaturen verbergen
series-stills-show = Miniaturen tonen
series-tab-seasons = Seizoenen & gerelateerd
series-seasons = Seizoenen
series-relations = Gerelateerd
series-seasons-here = Je bent hier
series-relations-joins = Gekoppeld aan { $title }
series-seasons-none = Geen seizoenen of gerelateerde titels op AniList
series-tags = Tags
series-hide-spoilers = Spoilers verbergen
series-spoilers = Spoilers
series-all-tags = Alle tags
series-tag = { $name }, { $rank }%
series-recommendations = Aanbevelingen
series-relation-owned = In je bibliotheek
series-relation-unreleased = Nog niet uit
series-relation-on-anilist = Op AniList
series-score-saved = Score opgeslagen
series-score-cleared = Score gewist

## GetShow.qml

get-show-the-client = de torrentclient
get-show-group-batch = Batch van { $group }
get-show-run = { $first } t/m { $last }
get-show-episodes =
    { $count ->
        [one] Aflevering { $list }
       *[other] Afleveringen { $list }
    }
get-show-episodes-inline =
    { $count ->
        [one] aflevering { $list }
       *[other] afleveringen { $list }
    }
get-show-sending-to = Versturen naar { $client }
get-show-go =
    { $count ->
        [one] { $count } aflevering ophalen
       *[other] { $count } afleveringen ophalen
    }
get-show-go-replace =
    { $count ->
        [one] { $count } aflevering ophalen en vervangen
       *[other] { $count } afleveringen ophalen en vervangen
    }
get-show-go-subscribe =
    { $count ->
        [one] { $count } aflevering ophalen en abonneren
       *[other] { $count } afleveringen ophalen en abonneren
    }
get-show-go-replace-subscribe =
    { $count ->
        [one] { $count } aflevering ophalen, vervangen en abonneren
       *[other] { $count } afleveringen ophalen, vervangen en abonneren
    }
get-show-subscribe = Abonneren op nieuwe afleveringen
get-show-nothing-new = Niets nieuws op te halen
get-show-pick-episode = Kies een aflevering
get-show-replace-off = Uit. Geselecteerde bestanden voor { $episodes } worden overgeslagen, omdat ze al in je bibliotheek staan. Zet aan om ze te vervangen.
get-show-replace-on = Bestaande bestanden voor { $episodes } worden naar de prullenbak verplaatst zodra de nieuwe downloads klaar zijn.
get-show-replace-on-the-way =
    { $count ->
        [one] { $episodes } wordt nu gedownload: die download wordt geannuleerd en de half gedownloade bestanden gaan naar de prullenbak.
       *[other] { $episodes } worden nu gedownload: die downloads worden geannuleerd en de half gedownloade bestanden gaan naar de prullenbak.
    }
get-show-kind-on-demand = Gestart als een zoekopdracht het nodig heeft
get-show-kind-rss-search = RSS-zoeken
get-show-kind-rss-feed = RSS-feed
get-show-kind-json-search = JSON-zoeken
get-show-kind-indexer-search = Indexer-zoeken
get-show-ready = Klaar
get-show-running = Draait
get-show-not-running = Draait niet
get-show-switched-off = Uitgezet
get-show-show-releases = Releases tonen
get-show-show-releases-on = Releases op { $name } tonen
get-show-try-again = Opnieuw proberen
get-show-searching = Zoeken
get-show-searching-source = { $name } doorzoeken
get-show-searching-elapsed = { $label }, { $seconds } s
get-show-releases =
    { $count ->
        [one] { $count } release
       *[other] { $count } releases
    }
get-show-releases-covered =
    { $count ->
        [one] { $count } release, { $cover } van { $total } afleveringen gedekt
       *[other] { $count } releases, { $cover } van { $total } afleveringen gedekt
    }
get-show-on-your-list = Op je lijst
get-show-plan-to-watch = Later kijken
get-show-on-your-list-tip = Het staat op je lijst
get-show-plan-to-watch-tip = Zet het op je Gepland-lijst
get-show-open-series-tip = De seriepagina: details, afleveringen en afspelen
get-show-about = Over de serie
get-show-about-tip = De seriepagina: verhaal, gerelateerde titels en trailer
get-show-next-in = Aflevering { $number } over { $wait }
get-show-airing = Loopt
get-show-finished = Afgelopen
get-show-total-episodes = { $count } afleveringen
get-show-downloading-episodes =
    { $count ->
        [one] { $count } aflevering downloaden
       *[other] { $count } afleveringen downloaden
    }
get-show-downloading-torrents =
    { $count ->
        [one] { $count } torrent downloaden
       *[other] { $count } torrents downloaden
    }
get-show-in-library = In je bibliotheek
get-show-not-in-library = Niet in je bibliotheek
get-show-downloading = Downloaden
get-show-stop-all = Alles stoppen
get-show-start-all = Alles starten
get-show-stop-all-tip = Stop elke download van deze serie; wat ze al hebben blijft
get-show-start-all-tip = Start elke download van deze serie opnieuw
get-show-cancel-all = Alles annuleren
get-show-cancel-all-tip = Annuleer elke download van deze serie en verplaats wat ze schreven naar de prullenbak
get-show-sources = Beschikbare bronnen
get-show-check-again = Opnieuw controleren
get-show-check-again-tip = Vraagt elke bron op aanvraag of hij draait. Start niets.
get-show-search-source = Zoek op { $name }
get-show-release-list = Elke release als lijst
get-show-your-library = Je bibliotheek
get-show-library-on-disk = { $have } van { $total } op schijf
get-show-library-downloading = { $count } downloaden
get-show-library-nothing = Nog niets
get-show-row-batch = { $group }, batch
get-show-batch-unlisted = afleveringen niet vermeld, de hele serie op titel, één torrent
get-show-nothing-new-picked = Niets nieuws geselecteerd
get-show-nothing-picked = Niets geselecteerd
get-show-pick-provider = Kies een bron
get-show-plan-line = { $episodes } van { $groups } op { $source }.
get-show-and = { $first } en { $second }
get-show-not-on-host = Niet op { $device }
get-show-host-has =
    { $count ->
        [one] { $device } heeft { $episodes } al.
       *[other] { $device } heeft { $episodes } al.
    }
get-show-library-has =
    { $count ->
        [one] Je bibliotheek heeft { $episodes } al.
       *[other] Je bibliotheek heeft { $episodes } al.
    }
get-show-together = totaal
get-show-torrents-unit =
    { $count ->
        [one] torrent
       *[other] torrents
    }
get-show-replace = Afleveringen die je al hebt vervangen
get-show-sequential = Op volgorde downloaden
get-show-sequential-on = Aan: elke nieuwe torrent haalt zijn stukken vanaf het begin, dus de eerste afleveringen zijn eerst klaar en je kunt kijken terwijl de rest downloadt. In totaal iets trager.
get-show-sequential-off = Uit: de client haalt stukken in de volgorde die de swarm aanbiedt.
get-show-rolling = Doorlopende downloads
get-show-rolling-on = Aan: { $count } afleveringen worden nu gedownload, en elke aflevering die je afkijkt start de volgende.
get-show-rolling-on-delete = Aan: { $count } afleveringen worden nu gedownload, en elke aflevering die je afkijkt start de volgende. Gekeken afleveringen worden vanzelf gewist.
get-show-rolling-off = Uit: elke geselecteerde aflevering downloadt tegelijk.
get-show-follow-off = Uit: nieuwe afleveringen verschijnen hier als gaten, en er downloadt niets vanzelf.
get-show-follow-no-feed = { $source } heeft geen feed om te volgen, dus nieuwe afleveringen kunnen daar niet vanzelf van downloaden.
get-show-follow-pick-group = Kies eerst een groep: een abonnement volgt één groep en kwaliteit.
get-show-follow-batch-only = { $group } heeft hier alleen een batch, dus er is geen feed met losse afleveringen om op te abonneren.
get-show-follow-on = Aan: een feed voor { $feed } op { $source }. Nieuwe afleveringen worden vanzelf gedownload zodra ze verschijnen.
get-show-confirm =
    { $count ->
        [one] { $episodes } wordt nu gedownload. Vervangen annuleert die download en verplaatst de half gedownloade bestanden naar de prullenbak.
       *[other] { $episodes } worden nu gedownload. Vervangen annuleert die downloads en verplaatst de half gedownloade bestanden naar de prullenbak.
    }
get-show-confirm-go = Annuleren en vervangen
get-show-state-error = Fout
get-show-state-files-missing = Bestanden ontbreken
get-show-state-stopped = Gestopt
get-show-state-waiting-peers = Wachten op peers
get-show-state-metadata = Metadata ophalen
get-show-state-queued = In wachtrij
get-show-state-checking = Bestanden controleren
get-show-state-allocating = Ruimte reserveren
get-show-state-moving = Bestanden verplaatsen
get-show-state-waiting = Wachten
get-show-a-batch = Een batch
get-show-no-group = Groep niet in de naam
get-show-likely = waarschijnlijk { $source }
get-show-tracker = tracker { $tracker }
get-show-not-known = Nog niet bekend
get-show-bytes-of = { $done } van { $size }
get-show-speed-down = { $speed }/s omlaag
get-show-time-left = nog { $wait }
get-show-stopping = Stoppen
get-show-starting = Starten
get-show-stop = Stop
get-show-start-tip = Opnieuw beginnen met downloaden
get-show-stop-tip = Downloaden stoppen; wat al gedownload is blijft bewaard
get-show-cancelling = Annuleren
get-show-cancel-tip = Annuleer deze download en verplaats wat hij schreef naar de prullenbak
get-show-episode-order = Op afleveringsvolgorde downloaden
get-show-episode-order-on = Aan: stukken komen vanaf het begin van elk bestand, dus de eerste afleveringen zijn eerst klaar.
get-show-cube-skipped = Aflevering { $number }: overgeslagen
get-show-cube-done = Aflevering { $number }: klaar
get-show-cube-percent = Aflevering { $number }: { $percent }%
get-show-fact-torrent = Torrent
get-show-fact-release = Release
get-show-fact-from = Van
get-show-fact-saving-to = Opslaan in
get-show-span-counting = Tellen
get-show-span-unknown = { $runs }?
get-show-span-episodes = Afleveringen { $runs }
get-show-cube-no-release = Aflevering { $number }: geen release van { $group }
get-show-seeders = { $count } seeders
get-show-cube-on-disk = al op schijf, klik om te vervangen
get-show-cube-downloading = wordt nu gedownload, klik om te vervangen
get-show-extra-complete-series = Complete serie
get-show-extra-multi-season = Meerdere seizoenen
get-show-extra-ova = OVA
get-show-extra-ovas = OVA's
get-show-extra-specials = Specials
get-show-extra-movie = Film
get-show-extra-movies = Films
get-show-extra-extras = Extra's
get-show-extra-ep = Afl. { $runs }
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +meer
get-show-other-zero = { $title } 0
get-show-span-note-plus = + { $items }
get-show-extra-count =
    { $count ->
        [one] + { $count } extra
       *[other] + { $count } extra's
    }
get-show-extra-videos =
    { $count ->
        [one] { $count } video
       *[other] { $count } video's
    }
get-show-extra-episodes-more = { $episodes } + meer
get-show-batch-counting-short = tellen…
get-show-plan-also = Ook in deze torrent
get-show-plan-different-show = Andere serie
get-show-plan-whole-torrent = hele torrent
get-show-plan-videos-unit =
    { $count ->
        [one] video
       *[other] video's
    }
get-show-plan-other-summary = Deze torrent is voor { $other }, niet voor { $show }.
get-show-plan-other-fallback = deze serie
get-show-plan-complete-with = Complete serie met { $items }.
get-show-plan-complete-only = Compleet seriepakket.
get-show-plan-includes = Bevat { $items }.
get-show-plan-items = { $items }.
get-show-plan-extra-beyond =
    { $count ->
        [one] { $count } extra video naast deze afleveringen.
       *[other] { $count } extra video's naast deze afleveringen.
    }
get-show-go-other = { $title } ophalen
get-show-go-other-batch = Batch van { $title } ophalen
get-show-go-more-count = { $base } + { $count } meer
get-show-go-more = { $base } + meer

## TorrentRow

torrent-row-state-downloading = Downloaden
torrent-row-state-stalled = Vastgelopen
torrent-row-state-metadata = Metadata ophalen
torrent-row-state-queued = In wachtrij
torrent-row-state-stopped = Gestopt
torrent-row-state-done = Klaar
torrent-row-state-seeding = Seeden
torrent-row-state-checking = Controleren
torrent-row-state-moving = Verplaatsen
torrent-row-state-error = Fout
torrent-row-state-files-missing = Bestanden ontbreken
torrent-row-state-making-room = Ruimte maken
torrent-row-state-finding-peers = Peers zoeken
torrent-row-state-waiting = Wachten
torrent-row-done-of-size = { $done } van { $size }
torrent-row-speed-down = { $speed }/s omlaag
torrent-row-speed-up = { $speed }/s omhoog
torrent-row-time-left = nog { $time }
torrent-row-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeders
    }
torrent-row-rolling = doorlopend, afleveringen { $next } t/m { $through } van { $total }
torrent-row-stop = Stop
torrent-row-seed = Seeden

## SourceRow

source-row-counts = { $count } series
source-row-counts-movies =
    { $movies ->
        [one] { $count } series, { $movies } filmmap
       *[other] { $count } series, { $movies } filmmappen
    }
source-row-unavailable = Niet beschikbaar
    .tip = Anibeam kan deze map niet bereiken. Staat hij op een schijf die niet is aangesloten of gekoppeld, sluit die dan aan en Anibeam pakt hem weer op. Is hij verplaatst, haal hem hier weg en voeg de nieuwe plek toe.
source-row-rescan = Opnieuw scannen
source-row-remove-question = { $name }, { $count } series en hun geschiedenis weghalen?

## StartSourceSheet

start-source-title = { $service } starten voor { $name }?
start-source-busy = { $service } starten. { $name } gaat aan zodra het antwoordt; dit kan tot een minuut duren.
start-source-body = { $service } is de dienst die { $name } doorzoekt voor Anibeam. Starten draait het op de achtergrond op deze computer, en het blijft draaien nadat Anibeam sluit.
start-source-starting = Starten

## SearchProgress

search-progress-why-slow = { $endpoint } reageert nu traag.
search-progress-searching = Zoeken
search-progress-seconds = { $seconds } s
search-progress-try = Probeer { $endpoint }

## ReleaseTable

release-table-col-release = Release
release-table-col-group = Groep
release-table-col-res = Res
release-table-col-rip = Rip
release-table-col-ep = Afl
release-table-col-size = Grootte
release-table-col-seeders = Seeders
release-table-col-leechers = Leechers
release-table-col-downloads = Downloads
release-table-col-released = Uitgebracht
release-table-tick-all = Alle releases selecteren
release-table-untick-all = Alle releases deselecteren
release-table-on-disk = Op schijf
release-table-other-on-disk = Andere release op schijf
release-table-season-batch = Batch seizoen { $season }
release-table-batch = Batch
release-table-via = via { $source }
release-table-season-episode = S{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = d MMMM yyyy, HH:mm
release-table-download = Download
release-table-more = en nog { $count }. Verfijn of sorteer de lijst om andere eerst te zien.
release-table-pick = Kies deze release

## DownloadsPage

downloads-title = Downloads
downloads-builtin-client = Ingebouwde client
downloads-start-done = { $name } draait en staat aan
downloads-disk-film = Film
downloads-disk-watched = { $size } gekeken
downloads-disk-all-watched = alles gekeken
downloads-delete-watched-menu =
    { $count ->
        [one] Elke gekeken aflevering: { $count } aflevering, { $size }
       *[other] Elke gekeken aflevering: { $count } afleveringen, { $size }
    }
downloads-delete-finished-menu =
    { $count ->
        [one] Elke afgelopen serie die je keek: { $count } serie, { $size }
       *[other] Elke afgelopen serie die je keek: { $count } series, { $size }
    }
downloads-titles-and = { $list } en { $last }
downloads-titles-more = { $list } en nog { $count }
downloads-delete-finished-none = Geen afgelopen series zijn helemaal gekeken
downloads-delete-watched-none = Niets gekeken staat op schijf
downloads-delete-finished-heading =
    { $count ->
        [one] { $count } afgelopen serie wissen, { $size }?
       *[other] { $count } afgelopen series wissen, { $size }?
    }
downloads-delete-finished-base = { $titles }. Alleen series die als afgelopen gemarkeerd zijn, met elke aflevering gekeken; lopende of onbevestigde series blijven. Al hun bestanden (ook extra's) worden naar de prullenbak verplaatst, en hun torrents worden uit { $client } verwijderd, zodat ze opnieuw gedownload kunnen worden.
downloads-delete-watched-heading =
    { $count ->
        [one] { $count } gekeken aflevering wissen, { $size }?
       *[other] { $count } gekeken afleveringen wissen, { $size }?
    }
downloads-delete-watched-base = Elke aflevering die je hebt gekeken, in alle series. Ongekeken afleveringen en extra's blijven. Bestanden en ondertitels worden naar de prullenbak verplaatst, zodat je ze kunt terughalen. Hun torrents worden uit { $client } verwijderd, zodat ze opnieuw gedownload kunnen worden.
downloads-move-to-trash = Naar prullenbak
downloads-remove-group-torrents =
    { $count ->
        [one] De torrent weghalen
       *[other] De { $count } torrents weghalen
    }
downloads-run-span = { $from } t/m { $to }
downloads-run-pair = { $first } en { $second }
downloads-gap-missing =
    { $count ->
        [one] Aflevering { $runs } ontbreekt
       *[other] Afleveringen { $runs } ontbreken
    }
downloads-gap-not-downloaded =
    { $count ->
        [one] Aflevering { $runs } niet gedownload
       *[other] Afl. { $runs } niet gedownload
    }
downloads-gap-then-not-downloaded = { $runs } niet gedownload
downloads-trying-query = { $query } proberen
downloads-client-settings = Instellingen torrentclient
downloads-error-unknown = Er ging iets mis. Probeer het opnieuw.
downloads-search-all-off = Alle bronnen staan uit. Zet er een aan om te zoeken.
downloads-turn-on = { $name } aanzetten
downloads-search-no-sources = Nog geen zoekbronnen. Voeg een bronlijst toe in Instellingen > Downloads.
downloads-no-sources = Nog geen bronnen om te doorzoeken
downloads-search-none-started = Geen bron kon de zoekopdracht starten. Probeer het zo opnieuw.
downloads-auto-resolution = Verfijnd tot { $resolution }, de hoogste beschikbare
downloads-search-one-failed = Zoeken op { $name } werkte niet. Probeer het opnieuw, of doorzoek een andere bron.
downloads-search-all-failed = Geen van de bronnen kon zoeken. Probeer het zo opnieuw.
downloads-narrowing-on = Verfijnen op { $name }
downloads-refine-zero = Dan blijft er niets over, dus de lijst blijft zoals hij is.
downloads-refine-no-match = Geen release past bij die term.
downloads-refine-empty = Typ een term om op te verfijnen.
downloads-refine-no-change = Dat verandert niets.
downloads-movie-tick-one = Selecteer één release en klik dan op Downloaden als film.
downloads-group-downloading = Downloaden
downloads-group-seeding = Seeden
downloads-group-done = Klaar
downloads-group-stopped = Gestopt
downloads-group-broken = Bestanden ontbreken
downloads-sub-nofeed = Kan niet volgen
downloads-sub-complete = Compleet
downloads-sub-airing = Loopt
downloads-sub-incomplete = Incompleet
downloads-sub-missing = Niet in de bibliotheek
downloads-torrents =
    { $count ->
        [one] { $count } torrent
       *[other] { $count } torrents
    }
downloads-rule-film-on-disk = Film, op schijf
downloads-rule-all-here = Alle { $total } hier
downloads-rule-next =
    { $predicted ->
        [yes] Afl. { $episode } verwacht over { $time }
       *[no] Afl. { $episode } over { $time }
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] Afl. { $episode } t/m { $through } verwacht over { $time }
       *[no] Afl. { $episode } t/m { $through } over { $time }
    }
downloads-rule-have-of = { $have } van { $total } hier
downloads-rule-have =
    { $count ->
        [one] { $count } aflevering hier
       *[other] { $count } afleveringen hier
    }
downloads-tag-not-downloaded = Niet gedownload
downloads-tag-missing = { $count } ontbreken
downloads-tag-n-not-downloaded = { $count } niet gedownload
downloads-tag-unknown = Onbekend
downloads-speed-down = { $speed }/s omlaag
downloads-time-left = nog { $time }
downloads-repair-trying = Kortere zoekopdrachten proberen
downloads-sent-to-client = { $title } naar { $client } gestuurd
downloads-sent-to-client-adding = { $title } naar { $client } gestuurd. Die wordt nog toegevoegd.
downloads-files-torrents = wat de torrents downloadden
downloads-files-torrents-remote = wat de torrents downloadden, gewist door { $client }
downloads-files-folder-and = { $folder } en { $torrents }
downloads-unsubscribe-heading = Abonnement op { $title } opzeggen?
downloads-followed-times = { $count } keer gevolgd
downloads-keep-one = Eén houden
downloads-keep-heading = Eén abonnement voor { $title } houden
downloads-keep-confirm =
    { $count ->
        [one] De andere verwijderen
       *[other] De andere { $count } verwijderen
    }
downloads-unsubscribe-base = De feed en downloadregel worden uit { $client } verwijderd, dus er worden geen nieuwe afleveringen gedownload.
downloads-unsubscribe-complete-heading = Alle { $count } complete series opzeggen?
downloads-unsubscribe-complete-base = Hun feeds en downloadregels worden uit { $client } verwijderd. Al hun afleveringen staan al in je bibliotheek.
downloads-files-folders-and-torrents = hun mappen en wat hun torrents downloadden
downloads-subscription-stays = { $base } Het abonnement blijft.
downloads-cancel-heading = { $title } annuleren?
downloads-cancel-group-base =
    { $count ->
        [one] De download stopt en wordt uit { $client } verwijderd.
       *[other] De { $count } downloads stoppen en worden uit { $client } verwijderd.
    }
downloads-files-so-far-it = wat hij tot nu toe heeft gedownload
downloads-files-so-far-they = wat ze tot nu toe hebben gedownload
downloads-cancel-download = Download annuleren
downloads-keep-downloading = Blijf downloaden
downloads-remove-heading = { $title } weghalen?
downloads-remove-group-base =
    { $count ->
        [one] De torrent wordt uit { $client } verwijderd; de bestanden blijven tenzij je hieronder het vakje aanvinkt.
       *[other] De { $count } torrents worden uit { $client } verwijderd; de bestanden blijven tenzij je hieronder het vakje aanvinkt.
    }
downloads-remove-detail-base =
    { $count ->
        [one] De { $count } torrent wordt uit { $client } verwijderd; de bestanden blijven tenzij je hieronder het vakje aanvinkt.
       *[other] De { $count } torrents worden uit { $client } verwijderd; de bestanden blijven tenzij je hieronder het vakje aanvinkt.
    }
downloads-remove-broken-heading = De torrents van alle { $count } series met ontbrekende bestanden weghalen?
downloads-remove-broken-base = Hun { $count } torrents worden uit { $client } verwijderd. Hun mappen ontbreken, dus er wordt geen bestand aangeraakt; abonnementen blijven.
downloads-remove-torrent-heading = Deze torrent weghalen?
downloads-files-it-downloaded = wat hij downloadde
downloads-cancel-torrent-heading = Deze download annuleren?
downloads-cancel-many-heading =
    { $count ->
        [one] { $count } download annuleren?
       *[other] { $count } downloads annuleren?
    }
downloads-cancel-many-base = Alle downloads van deze serie stoppen en worden uit { $client } verwijderd.
downloads-cancel-many-finished = { $base } De voltooide ({ $count }) worden ook uit { $client } verwijderd, en hun bestanden blijven.
downloads-cancel-all = Alles annuleren
downloads-summary-connecting = Verbinden.
downloads-summary-client-on = { $client } { $version } is gekoppeld.
downloads-summary-client-off = { $client } is niet gekoppeld. Controleer het adres en wachtwoord in Instellingen > Downloads.
downloads-summary-native = Anibeam doorzoekt je bronnen zelf.
downloads-summary-native-with = Anibeam doorzoekt je bronnen zelf. { $client }
downloads-subscribed-as = Geabonneerd als { $name }.
downloads-asked-to-subscribe = { $client } gevraagd om zich te abonneren op { $name }. Dat wordt nog ingesteld.
downloads-repaired =
    { $count ->
        [one] { $name } hersteld: de feed vindt { $count } release
       *[other] { $name } hersteld: de feed vindt { $count } releases
    }
downloads-repaired-keeps =
    { $count ->
        [one] { $name } hersteld: de feed vindt { $count } release en de regel houdt “{ $term }”
       *[other] { $name } hersteld: de feed vindt { $count } releases en de regel houdt “{ $term }”
    }
downloads-sent-torrents =
    { $count ->
        [one] { $count } torrent naar { $client } gestuurd.
       *[other] { $count } torrents naar { $client } gestuurd.
    }
downloads-sent-torrents-adding =
    { $count ->
        [one] { $count } torrent naar { $client } gestuurd. Die wordt nog toegevoegd.
       *[other] { $count } torrents naar { $client } gestuurd. Ze worden nog toegevoegd.
    }
downloads-added-torrents =
    { $count ->
        [one] { $count } torrent toegevoegd.
       *[other] { $count } torrents toegevoegd.
    }
downloads-trashed-paths =
    { $count ->
        [one] { $count } pad van { $title } naar de prullenbak verplaatst
       *[other] { $count } paden van { $title } naar de prullenbak verplaatst
    }
downloads-show-gone = Die serie staat niet meer in de bibliotheek
downloads-activity-hide = Activiteit verbergen
downloads-activity = Activiteit
downloads-moving =
    { $count ->
        [one] { $count } actieve download
       *[other] { $count } actieve downloads
    }
downloads-back = Terug naar Downloads
downloads-chip-search-ready = Zoeken klaar
downloads-chip-search-starting = Zoeken start
downloads-chip-search-off = Zoeken uit
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } uit
downloads-chip-client-not-connected = { $client } is niet gekoppeld. Verbind opnieuw, of controleer het adres in Instellingen
downloads-chip-client-switch = Klik om van client te wisselen
downloads-connecting = Verbinden
downloads-reconnect = Opnieuw verbinden
downloads-search-placeholder = Zoek een serie, of een releasenaam
downloads-search-go-tip = Zoek releasenamen op { $names }
downloads-search-go-off = Alle bronnen staan uit.
downloads-suggest-airing =
    { $predicted ->
        [yes] Loopt, aflevering { $episode } verwacht over { $time }
       *[no] Loopt, aflevering { $episode } over { $time }
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] Loopt, afleveringen { $episode } t/m { $through } verwacht over { $time }
       *[no] Loopt, afleveringen { $episode } t/m { $through } over { $time }
    }
downloads-suggest-finished = Afgelopen
downloads-suggest-in-library = In je bibliotheek
downloads-suggest-on-anilist = Op AniList, niet in je bibliotheek
downloads-plan-to-watch = Later kijken
downloads-suggest-release-search = Zoek in plaats daarvan releasenamen voor “{ $query }” op { $names }
downloads-key-return = Enter
downloads-magnet-invalid = Deze magnetlink wijst geen torrent aan
downloads-magnet-film = Als film downloaden
downloads-sources = Bronnen
downloads-source-hint-starting = starten
downloads-source-hint-down = draait niet
downloads-source-with-state = { $name }: { $state }
downloads-source-tip-down = { $name } heeft een hulpdienst nodig die niet draait. Klik om hem te starten.
downloads-source-tip-on = Zoekopdrachten gaan naar { $name }. Klik om het uit te zetten.
downloads-source-tip-off = Uitgezet. Klik om { $name } weer te vragen.
downloads-source-tip-url = { $tip } { $url }
downloads-check = Controleren
    .tip = Vraagt of elke bron op aanvraag draait. Start niets.
downloads-check-busy = Controleren
downloads-back-to-grid = Terug naar het raster
    .tip = Terug naar { $title } en wat elke bron vond. Escape doet hetzelfde.
downloads-releases-on =
    { $count ->
        [one] { $count } release op { $name }
       *[other] { $count } releases op { $name }
    }
downloads-found-searching = zoeken
downloads-found-failed = mislukt
downloads-found-cancelled = geannuleerd
downloads-found-retry-tip =
    { $why }
    Klik om het opnieuw te proberen
downloads-facet-groups = Releasegroep
downloads-facet-quality = Kwaliteit
downloads-facet-words = Woorden
downloads-filters-fewer = Minder filters
downloads-filters-more = Meer filters ({ $count })
downloads-narrow-placeholder = Verfijn op een term, of -term om weg te laten
downloads-best-match = Beste match
    .tip = Houdt de releases die op de beste lijken: { $query }
downloads-best-match-none = Geen release springt hier uit
downloads-strip-have-of = { $have } van { $total } afleveringen op schijf
downloads-strip-have =
    { $count ->
        [one] { $count } aflevering op schijf
       *[other] { $count } afleveringen op schijf
    }
downloads-strip-next =
    { $predicted ->
        [yes] aflevering { $episode } verwacht over { $time }
       *[no] aflevering { $episode } over { $time }
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] afleveringen { $episode } t/m { $through } verwacht over { $time }
       *[no] afleveringen { $episode } t/m { $through } over { $time }
    }
downloads-strip-complete = compleet
downloads-strip-line-more = { $disk }, { $more }.
downloads-sentence = { $text }.
downloads-strip-none-on-disk = Geen van deze releases is voor een aflevering die je al hebt.
downloads-strip-on-disk =
    { $count ->
        [one] { $count } release hier is het bestand dat je hebt, gemarkeerd als Op schijf
       *[other] { $count } releases hier zijn het bestand dat je hebt, gemarkeerd als Op schijf
    }
downloads-strip-other-on-disk =
    { $count ->
        [one] { $count } release is voor een aflevering die je van een andere release hebt
       *[other] { $count } releases zijn voor een aflevering die je van een andere release hebt
    }
downloads-strip-both = { $first }; { $second }.
downloads-tick-missing =
    { $count ->
        [one] De { $count } ontbrekende aflevering selecteren
       *[other] De { $count } ontbrekende afleveringen selecteren
    }
    .tip = Selecteert voor elke ontbrekende aflevering de release met de meeste seeders
downloads-open-in-library = Openen in bibliotheek
downloads-not-this-show = Niet deze serie
downloads-no-releases = Geen releases
downloads-try-source = Probeer { $name }
downloads-ticked =
    { $count ->
        [one] { $count } release geselecteerd
       *[other] { $count } releases geselecteerd
    }
downloads-nothing-ticked = Niets geselecteerd
downloads-ticked-size = { $size } totaal.
downloads-tick-all = Alles selecteren
downloads-working = Bezig
downloads-download-ticked =
    { $count ->
        [one] { $count } release downloaden
       *[other] { $count } releases downloaden
    }
downloads-download-shown = De { $count } getoonde downloaden
downloads-download-all = Alle { $count } downloaden
downloads-download-movie = Downloaden als film
    .tip = Eén geselecteerde release, direct in de filmmap opgeslagen
downloads-subscribe = Abonneren
downloads-name-placeholder = Uit de eerste release gehaald
downloads-subscribe-search = Abonneren op deze zoekopdracht
downloads-subscribe-no-feed = Hier is geen feed om op te abonneren
downloads-preview-again = Toon de regel opnieuw
downloads-preview-show = Toon de regel die het maakt
downloads-preview-from = Van { $host }
downloads-preview-from-named = Van { $host } ({ $name })
downloads-preview-must = Moet { $terms } bevatten
downloads-preview-must-not = Mag { $terms } niet bevatten
downloads-lens-gaps-count = Gaten in je bibliotheek  { $count }
downloads-lens-airing-count = Loopt  { $count }
downloads-lens-following-count = Gevolgd  { $count }
downloads-lens-downloaded-count = Gedownload  { $count }
downloads-nothing-missing = Niets ontbreekt
downloads-need-files =
    { $count ->
        [one] Bij { $count } download ontbreken bestanden
       *[other] Bij { $count } downloads ontbreken bestanden
    }
downloads-need-errors =
    { $count ->
        [one] { $count } download is gestopt door een fout
       *[other] { $count } downloads zijn gestopt door een fout
    }
downloads-need-show = Tonen
downloads-lens-airing-none = Niets in je bibliotheek loopt
downloads-airing-now = Nu uitgezonden
downloads-lens-following = Gevolgd
downloads-card-next =
    { $predicted ->
        [yes] Aflevering { $episode } verwacht over { $time }
       *[no] Aflevering { $episode } over { $time }
    }
downloads-card-next-span =
    { $predicted ->
        [yes] Afleveringen { $episode } t/m { $through } verwacht over { $time }
       *[no] Afleveringen { $episode } t/m { $through } over { $time }
    }
downloads-rules-error = Anibeam kon je abonnementen niet lezen. Probeer het zo opnieuw.
downloads-removing-to-go = Weghalen, nog { $count }
downloads-unsubscribe-all = Alle { $count } opzeggen
downloads-unsubscribe = Opzeggen
downloads-no-rules = Geen abonnementen
downloads-search = Zoeken
downloads-usage-watched = Gekeken
downloads-usage-not-watched = Niet gekeken
downloads-deleting = Wissen
downloads-delete-watched = Gekeken wissen
downloads-delete-watched-frees = { $size } gekeken wissen
downloads-remove-all = Alle { $count } weghalen
downloads-on-disk = Op schijf
downloads-nothing-downloaded = Niets gedownload
downloads-client-off-title = { $client } is niet gekoppeld
downloads-connect-again = Opnieuw verbinden
downloads-view-grid = Raster
downloads-view-list = Lijst
downloads-chip-subscribed = Geabonneerd
downloads-speed-up = { $speed }/s omhoog
downloads-broken-some = { $count } met ontbrekende bestanden
downloads-tag-watched = Gekeken

## PlayerDelays.qml

player-delays-title = Vertraging
player-delays-subtitles = Ondertitels
player-delays-audio = Audio
player-delays-subtitles-earlier = Ondertitels 0,1 s eerder
player-delays-subtitles-later = Ondertitels 0,1 s later
player-delays-audio-earlier = Audio 0,1 s eerder
player-delays-audio-later = Audio 0,1 s later
player-delays-reset = Tot het volgende bestand op 0 zetten
player-delays-none = Geen vertraging

## TrackPicker.qml

track-picker-off = Uit

## RollControls.qml

roll-controls-window = { $ahead } klaar houden: afleveringen { $next } t/m { $through } van { $total }
roll-controls-window-watched = { $ahead } klaar houden: afleveringen { $next } t/m { $through } van { $total }, { $watched } gekeken
roll-controls-more = Nog { $count } ophalen
roll-controls-more-tip = Download de volgende afleveringen nu. Doorlopende downloads gaan verder zodra je bij bent.
roll-controls-fewer-tip = Houd er één minder klaar
roll-controls-ahead = { $count } vooruit
roll-controls-further-tip = Houd er één meer klaar
roll-controls-all = Alles ophalen
roll-controls-all-tip = Stop met een paar klaar houden en download elke resterende aflevering
roll-controls-all-question = Alle { $count } resterende afleveringen downloaden?

## PlayerChrome.qml

player-chrome-delays = Vertraging ondertitels en audio
player-chrome-audio = Audiospoor
player-chrome-subtitles = Ondertitels
player-chrome-subtitles-off = Ondertitels uit
player-chrome-casting-to = Casten naar { $device }
player-chrome-cast = Casten naar een tv
player-chrome-mark-watched = Als gekeken markeren
player-chrome-shortcuts = Sneltoetsen
player-chrome-fullscreen = Volledig scherm
player-chrome-exit-fullscreen = Volledig scherm sluiten
player-chrome-stay = Blijven
player-chrome-skip-intro = Intro overslaan
player-chrome-skip-outro = Outro overslaan
player-chrome-playing-on = Speelt op { $device }
player-chrome-replay = Opnieuw afspelen

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = 10 seconden terug
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = 10 seconden vooruit
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = Hier afspelen

## PlayerPage.qml

player-title = Speler
player-next = Volgende
player-next-season = Volgend seizoen
player-extra-no-next = Een extra heeft geen volgende aflevering
player-last-episode = Dit is de laatste aflevering
player-extra-no-previous = Een extra heeft geen vorige aflevering
player-first-episode = Dit is de eerste aflevering
player-resumed-at = Hervat bij { $time }
player-start-over = Opnieuw beginnen
player-audio-track = Audio: { $track }
player-subtitles-track = Ondertitels: { $track }
player-subtitles-on = Ondertitels: aan
player-subtitles-off = Ondertitels uit
player-no-subtitles = Dit bestand heeft geen ondertitels
player-delay-seconds = { $value } s
player-audio-delay = Audiovertraging { $value }
player-subtitle-delay = Ondertitelvertraging { $value }
player-volume = Volume { $volume }
player-speed = Snelheid { $speed }×
player-hold-fast = 2× zolang ingedrukt
player-no-chapters = Dit bestand heeft geen hoofdstukken
player-last-chapter = Dit is het laatste hoofdstuk
player-chapter = Hoofdstuk { $number }
player-chapter-titled = Hoofdstuk { $number }: { $title }
player-screenshot-saved = Opgeslagen in Pictures/Anibeam
player-skipped-intro = Intro overgeslagen
player-skipped-outro = Outro overgeslagen
player-undo = Ongedaan maken
player-not-tracked-because = Niet bijgehouden: { $reason }.
player-outcome-said = { $tracker }: { $words }
player-outcome-failed = { $tracker } kon niet worden bijgewerkt
player-outcome-ok = { $tracker } ok
player-outcome-at = { $tracker } op { $progress }
player-outcome-tracked = Bijgehouden
player-outcome-not-tracked = Niet bijgehouden
player-outcome-could-not-update = Kon je lijst niet bijwerken
player-outcome-tracked-list = Bijgehouden: { $list }
player-outcome-not-tracked-list = Niet bijgehouden: { $list }
player-outcome-failed-list = Kon je lijst niet bijwerken: { $list }
player-rated = Score { $score }
player-score-failed = Kon de score niet opslaan
player-would-not-play = Deze aflevering wilde niet spelen. Het bestand is misschien beschadigd of weg.
player-get-it-again = Opnieuw ophalen
player-frame = Frame { $number } op { $time }
player-audio-title = Audio
player-subtitles-title = Ondertitels
player-cast-to = Casten naar
player-cast-looking = Chromecasts en tv's zoeken
player-cast-unreachable = Kon de tv niet bereiken
player-cast-tv = TV
player-cast-stop = Casten naar { $device } stoppen
player-cast-connecting = Verbinden
player-cast-loading = Laden
player-cast-playing = Speelt
player-cast-paused = Gepauzeerd
player-cast-finished = Afgelopen
player-cast-stopped = Gestopt
player-cast-device = { $device }, { $kind }
player-rate-prompt = De laatste aflevering is bijgehouden. Deze serie een score geven?
player-rate = Score geven
player-not-now = Niet nu
player-rewatching = Serie aan het herkijken?

## EndpointReposPanel.qml

endpoint-repos-panel-title = Bronlijsten
endpoint-repos-panel-could-not-start = Anibeam kon dat niet starten. Probeer het zo opnieuw.
endpoint-repos-panel-needs-value = { $name } heeft een waarde nodig
endpoint-repos-panel-values-of = Waarden van { $name }
endpoint-repos-panel-asks-again = { $name } versie { $version } vraagt het opnieuw
endpoint-repos-panel-needs-fields = Heeft { $fields } nodig voordat het zoekt.
endpoint-repos-panel-no-longer-offered = Wordt niet meer aangeboden door de bronlijst.
endpoint-repos-panel-update-requests-to = De update stuurt verzoeken naar { $host }.
endpoint-repos-panel-unreadable = Kon deze bronlijst niet lezen. Klik op Lijsten vernieuwen om het opnieuw te proberen.
endpoint-repos-panel-checking = Controleren
endpoint-repos-panel-add = Toevoegen
endpoint-repos-panel-fingerprint = Vingerafdruk sleutel  { $fingerprint }
endpoint-repos-panel-saving = Opslaan
endpoint-repos-panel-install = Installeren
endpoint-repos-panel-update = Bijwerken
endpoint-repos-panel-added-by-you = door jou toegevoegd
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = Bijwerken naar v{ $version }
endpoint-repos-panel-add-value = Waarde toevoegen
endpoint-repos-panel-change = { $fields } wijzigen
endpoint-repos-panel-asks-for = Vraagt om je { $fields }.
endpoint-repos-panel-by-hand = Handmatig toevoegen
endpoint-repos-panel-name = Naam
endpoint-repos-panel-refreshing = Vernieuwen
endpoint-repos-panel-refresh = Lijsten vernieuwen
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = Deze bronlijst uit de link toevoegen?
endpoint-repos-panel-link-no-url = Deze link bevat geen adres van een bronlijst.
endpoint-repos-panel-link-not-a-url = Het adres van de bronlijst in deze link kon niet worden gelezen.
endpoint-repos-panel-link-not-https = Het adres van de bronlijst in deze link gebruikt geen https, dus er is niets toegevoegd.
endpoint-repos-panel-adult-name = { $name } (18+)

## SourceAttach.qml

source-attach-placeholder = Plak het adres van een bronlijst
source-attach-what = Wat is een bronlijst?
source-attach-recent = Eerder gebruikt
source-attach-added = { $count ->
    [one] { $name } toegevoegd: { $count } bron staat aan.
   *[other] { $name } toegevoegd: { $count } bronnen staan aan.
}
source-attach-added-none = { $name } toegevoegd. Geen nieuwe bron om aan te zetten.
source-attach-waiting = { $count ->
    [one] { $names } vraagt eerst om een waarde.
   *[other] { $names } vragen eerst om een waarde.
}
source-attach-fill-in = Invullen

## ScheduleSheet.qml

schedule-episodes-range = Afleveringen { $first } t/m { $last }
schedule-day-format = ddd d MMM yyyy
schedule-month-format = MMMM yyyy
schedule-tile-day-format = d MMM
schedule-tile-month-format = MMM yyyy
schedule-some-time-in = Ergens in { $year }
schedule-no-date-yet = Nog geen datum
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = Geen datum
schedule-tile-last = Laatste
schedule-tile-out = Uit
schedule-ends-at = Eindigt bij aflevering { $number }
schedule-dated-by-site = { $count } gedateerd door { $site }
schedule-dated-by-record = { $count } uit metadata
schedule-set-by-you = { $count } door jou ingesteld
schedule-guessed-weekly = { $count } wekelijks geschat
schedule-nothing-set = Nog niets ingesteld
schedule-saved = Opgeslagen
schedule-cleared = Schemanotities gewist
schedule-title = Afleveringen en data
schedule-season = Seizoen { $number }
schedule-ask-agent = Vraag { $agent }
schedule-done-pasting = Klaar met plakken
schedule-paste-list = Lijst plakken
schedule-agent-looking = { $agent } zoekt de data op. Er wordt niets opgeslagen tot je op Opslaan drukt.
schedule-agent-stopped = { $agent } is gestopt: { $error }
schedule-stop = Stop
schedule-paste-placeholder = Plak een releaselijst, een tabel of een bericht
schedule-show-more = Meer afleveringen tonen
schedule-picked-one = Aflevering { $number }:
schedule-picked = { $count ->
    [one] { $count } aflevering:
   *[other] { $count } afleveringen:
}
schedule-date-placeholder = 7 jan, maart 2027, 2027
schedule-set-date = Datum instellen
schedule-weekly = Wekelijks
schedule-not-last = Niet de laatste
schedule-last-episode = Laatste aflevering
schedule-clear-date = Datum wissen

## ShowPage.qml

show-title = Serie
show-runtime-each = { $runtime } per stuk
show-add-to-list = Op lijst zetten
show-moving-to = Naar { $list } zetten
show-moved-to = Naar { $list } gezet
show-relation-related = Verwant
show-relation-format = { $relation }, { $format }
show-no-poster = Geen poster
show-reading-anilist = AniList lezen
show-not-in-library = Niet in je bibliotheek
show-get-episodes = Afleveringen ophalen
show-trailer = Trailer
show-forecast = { $percent }% voor jou
show-because-you-watched = Omdat je keek
show-hidden-loved = { $count ->
    [one] Past bij een verborgen tag die je meestal leuk vindt
   *[other] Past bij { $count } verborgen tags die je meestal leuk vindt
}
show-you-gave-it = Je gaf het een { $score }
show-story = Verhaal
show-related = Verwant
show-recommendations = Aanbevelingen
show-from-anilist = Van AniList
show-reading-rest = De rest van AniList lezen

## ConnectSheet.qml

connect-connected-to = Gekoppeld met { $name }
connect-connect-to = { $name } koppelen
connect-did-not-finish = Het inloggen is niet afgerond
connect-finish-in-browser = Rond af in je browser
connect-signed-in-anilist = Ingelogd als { $account }. Je lijst staat op de pagina Kijken.
connect-signed-in-mal = Ingelogd als { $account }. Afleveringen worden daar gemarkeerd terwijl je kijkt.
connect-page-open = De inlogpagina van { $name } staat open in je browser. Keur Anibeam daar goed en dit venster sluit vanzelf.
connect-page-opening = De inlogpagina van { $name } openen in je browser.
connect-open-watching = Kijken openen
connect-done = Klaar
connect-open-again = Open de inlogpagina opnieuw
connect-client-secret = Client secret
connect-save-try-again = Opslaan en opnieuw proberen
connect-change-client-id = Client ID wijzigen
connect-step-create-anilist = Maak de client aan op AniList
connect-step-create-mal = Maak de app aan op MyAnimeList
connect-step-create-anilist-body = Open de ontwikkelaarsinstellingen van AniList, maak een nieuwe client aan en plak dit adres precies zoals het hier staat in het vak Redirect URL.
connect-step-create-mal-body = Open de API-pagina van MyAnimeList, maak een ID aan met App Type "other" en plak dit adres precies zoals het hier staat in het vak App Redirect URL.
connect-open-developer-page = Ontwikkelaarspagina openen
connect-copy-address = Adres kopiëren
connect-step-paste-id = Plak het ID van de app
connect-step-paste-id-anilist = AniList noemt het Client ID: het getal op de pagina van je nieuwe client.
connect-step-paste-id-mal = MyAnimeList noemt het Client ID: de lange tekenreeks op de pagina van je nieuwe app.
connect-client-id = Client ID
connect-client-secret-web = Client secret (alleen voor web-apps)
connect-step-connect-body = Je browser opent zodat je kunt inloggen bij { $name } en Anibeam kunt goedkeuren.

## SettingsPage

settings-title = Instellingen
settings-search-placeholder = Instellingen zoeken
settings-needs-attention = Vraagt aandacht
settings-section-library = Bibliotheek
settings-section-player = Speler
settings-section-accounts = Accounts
settings-section-appearance = Weergave
settings-section-playback = Afspelen
settings-section-keys = Toetsenbord
settings-section-downloads = Downloads
settings-section-tracking = Bijhouden
settings-section-connections = Verbindingen
settings-section-plugins = Plug-ins
settings-section-browse = Ontdekken
settings-section-storage = Gegevens en opslag
settings-section-security = Beveiliging en privacy
settings-section-advanced = Geavanceerd
settings-section-about = Over
settings-section-supporters = Supporters
settings-section-developer = Ontwikkelaar
settings-results =
    { $count ->
        [one] { $count } instelling past
       *[other] { $count } instellingen passen
    }
settings-results-none = Niets past
settings-find-folders =
    .words = map toevoegen scannen opnieuw weghalen bron pad collectie
settings-find-matching =
    .words = metadata serie-info bron anilist tvmaze volgorde koppelen
settings-find-hidden-shows =
    .words = verborgen tonen
settings-find-hidden-airing =
    .words = niet interessant uitgezonden opnieuw tonen
settings-find-calendar =
    .words = agenda kalender ics ical uitzending schema abonneren
settings-find-anime-lists =
    .words = anilist myanimelist mal inloggen koppelen login account ontkoppelen tracker
settings-find-main-list =
    .words = voortgang kaarten hoofdtracker
settings-find-sync-now =
    .words = vernieuwen voortgang lijsten tracker sync
settings-find-on-hold =
    .words = in de wacht gepauzeerd inactief stil dagen
settings-find-language =
    .words = taal vertaling locale nederlands engels
settings-find-title-language =
    .words = titel romaji engels japans naam
settings-find-mode =
    .words = donker licht systeem thema nacht
settings-find-theme =
    .words = kleur kleuren terminal bureaublad systeem thema bron kitty kleurenschema base16 markering
settings-find-text-size =
    .words = lettertype tekst woorden groter kleiner zoom schaal lezen toegankelijkheid
settings-find-density =
    .words = compact ruim ruimte grootte
settings-find-poster-size =
    .words = kaarten klein middel groot
settings-find-grid-display =
    .words = compact ruim raster kaarten posters titels onder weergave
settings-find-out-now =
    .words = uitgezonden nu uit kaarten lijst rijen stijl banner posters
settings-find-out-now-cards =
    .words = uitgezonden nu uit raster kolommen rijen indeling
settings-find-reduce-motion =
    .words = animatie beweging toegankelijkheid
settings-find-app-icon =
    .words = icoon logo launcher dock taakbalk venster donker
settings-find-skip-intros =
    .words = opening op automatisch overslaan aniskip hoofdstukken
settings-find-skip-outros =
    .words = ending ed aftiteling automatisch overslaan aniskip
settings-find-mpv-settings =
    .words = mpv.conf config geavanceerd
settings-find-discord =
    .words = discord rich presence status profiel
settings-find-next-episode =
    .words = volgende knop titel autoplay einde
settings-find-subtitle-languages =
    .words = taal spoor ondertitels subs
settings-find-audio-languages =
    .words = taal spoor audio dub japans
settings-find-start-over =
    .words = herstellen standaard ondertitelstijl
settings-find-size =
    .words = schaal grootte ondertitels
settings-find-position =
    .words = hoogte marge positie ondertitels
settings-find-styled =
    .words = ass overschrijven forceren
settings-find-font =
    .words = lettertype
settings-find-text-colour =
    .words = kleur kleuren
settings-find-outline =
    .words = rand omlijning
settings-find-background =
    .words = vak achtergrond doorzichtigheid
settings-find-bold =
    .words = vet dikte
settings-find-keys-player =
    .words = toetsenbord sneltoetsen toetsen hotkeys
settings-find-keys-player-around =
    .words = toetsenbord sneltoetsen volledig scherm volgende vorige aflevering terug
settings-find-keys-around =
    .words = toetsenbord sneltoetsen terug vooruit rechtsklik menu volledig scherm
settings-find-keys-anywhere =
    .words = toetsenbord sneltoetsen toetsen hotkeys instellingen afsluiten
settings-find-torrent-client =
    .words = qbittorrent wachtwoord gebruikersnaam adres webui seedbox
settings-find-next-few =
    .words = doorlopend afleveringen vooruit wissen gekeken houden bewaren schijfruimte
settings-find-seeding =
    .words = seed seeden seeding upload uploaden ratio verhouding torrent kamers
settings-find-unsubscribe =
    .words = opzeggen feeds afgelopen
settings-find-delete-watched =
    .words = wissen verwijderen gekeken afgerond series schijfruimte vrijmaken opruimen prullenbak
settings-find-last-search =
    .words = downloads zoekopdracht onthouden
settings-find-search-sources =
    .words = endpoints feeds config bronnen
settings-find-source-lists =
    .words = repo repos endpoint ondertekend endpoints jackett prowlarr bronlijst
settings-find-share-tailscale =
    .words = telefoon android tailnet op afstand host
settings-find-stream =
    .words = streamen afspelen casten afleveringen telefoon bestanden
settings-find-devices =
    .words = vertrouwen vertrouwd uitzetten blokkeren apparaat tailscale
settings-find-paired =
    .words = koppelen koppeling gekoppeld ontkoppelen telefoon apparaat verwijderen code
settings-find-back-up =
    .words = exporteren back-up bestand json
settings-find-restore =
    .words = importeren herstellen bestand json
settings-find-image-cache =
    .words = posters wissen afbeeldingen schijf cache
settings-find-files =
    .words = database gegevens config cache map pad
settings-find-help-folders =
    .words = help map indeling namen afleveringen seizoenen films bestanden structuur
settings-find-help-else =
    .words = help instellen introductie rondleiding melden bug probleem issue
settings-find-version =
    .words = build wat is nieuw changelog versie
settings-find-setup =
    .words = eerste start rondleiding introductie opnieuw instellen
settings-find-updates =
    .words = stabiel nightly kanaal controleren updates
settings-find-developer-options =
    .words = debug timing ontwikkelaar
settings-find-ratings =
    .words = imdb bronvermelding beoordelingen
settings-find-tmdb =
    .words = tmdb themoviedb bronvermelding credits films bioscoopfilms
settings-find-usage =
    .words = gebruikslog telemetrie statistieken versturen exporteren
settings-find-licenses =
    .words = open source licenties gpl juridisch
settings-find-privacy-policy =
    .words = privacybeleid juridisch privacy
settings-find-supporters =
    .words = steunen doneren patreon ko-fi kofi sponsor discord
settings-find-time-format =
    .words = klok tijd 12u 24u uur notatie am pm
settings-find-date-format =
    .words = datum kalender jjjj yyyy mm dd notatie
settings-find-update-after-watching =
    .words = auto markeren voortgang bijwerken tracker gekeken
settings-find-open-menu-on-add =
    .words = bijhouden menu toevoegen bibliotheek vragen
settings-find-show-airing-time =
    .words = volgende aflevering uitzending aftellen schema tijd
settings-find-show-recommended =
    .words = aanbevolen voor jou ontdekken start verbergen tonen

## SettingsDownloadsTab

settings-downloads-title = Downloads
settings-downloads-torrent-trying = { $client } proberen.
settings-downloads-torrent-answered = Verbonden met { $client } { $version }.
settings-downloads-torrent-failed = { $client } kon niet verbinden. Controleer adres en wachtwoord en test opnieuw.
settings-downloads-torrent-untried = Nog niet geprobeerd.
settings-downloads-password-saved = Er is hier een wachtwoord voor deze client opgeslagen.
settings-downloads-password-anirss = Het wachtwoord dat de zoekhulp opsloeg wordt gebruikt; sla er hier een op om daar niet meer van af te hangen.
settings-downloads-password-none = Geen wachtwoord opgeslagen. Onnodig als de client deze machine geen login vraagt.
settings-downloads-torrent-title = Torrentclient
settings-downloads-which-client = Welke client
settings-downloads-pick-for-me = Auto
settings-downloads-my-own = Mijn eigen
settings-downloads-built-in = Ingebouwd
settings-downloads-add-client = Toevoegen
settings-downloads-name = Naam
settings-downloads-name-placeholder = Genoemd naar het adres
settings-downloads-address = Adres
settings-downloads-username = Gebruikersnaam
settings-downloads-password = Wachtwoord
settings-downloads-secret-saved = Opgeslagen
settings-downloads-secret-unset = Niet ingesteld
settings-downloads-save-to = Opslaan in
settings-downloads-save-to-client = De eigen map van qBittorrent
settings-downloads-save-to-reset = Herstellen
settings-downloads-save-to-pick = Downloads opslaan in
settings-downloads-connection = Verbinding
settings-downloads-details = Details
settings-downloads-details-torrent = Fout gemeld door { $client }.
settings-downloads-test-trying = Proberen
settings-downloads-test-save = Opslaan en testen
settings-downloads-test = Testen
settings-downloads-roll-title = Doorlopende downloads
settings-downloads-roll-big = Vanzelf aan voor lange series
settings-downloads-roll-ahead = Afleveringen vooruit
settings-downloads-unit-episodes = afleveringen
settings-downloads-roll-over = Doorlopend bij series langer dan
settings-downloads-roll-watched = Gekeken afleveringen
settings-downloads-roll-delete = Gekeken afleveringen wissen
settings-downloads-keep-behind = Gekeken afleveringen bewaren
settings-downloads-seeding-title = Seeden
settings-downloads-seeding-rooms = Kamers om samen te kijken
settings-downloads-disk-title = Schijfruimte
settings-downloads-watched-on-disk = Gekeken afleveringen op schijf
settings-downloads-watched-none = Geen
settings-downloads-subscriptions-title = Abonnementen en zoekopdrachten
settings-downloads-last-search = Laatste zoekopdracht houden
settings-downloads-prune = Afgelopen series opzeggen
settings-downloads-magnet = Magnetlinks
settings-downloads-magnet-anibeam = Anibeam opent ze
settings-downloads-magnet-other = Een andere app opent ze
settings-downloads-magnet-none = Niets opent ze
settings-downloads-magnet-use = Open ze in Anibeam
settings-downloads-unsaved = Niet-opgeslagen wijzigingen
settings-downloads-discard = Weggooien

## SettingsDeveloperTab

settings-developer-title = Ontwikkelaar
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds } s
settings-developer-switches = Schakelaars
settings-developer-load-images = Afbeeldingen laden
settings-developer-overlay = Overlay paginaladen
settings-developer-hitboxes = Hitbox-overlay (F3, G)
settings-developer-read-cache = Bibliotheekleesacties bewaren
settings-developer-poster-pool = Posters vooraf laden
settings-developer-options = Ontwikkelaarsopties
settings-developer-memory = Geheugen
settings-developer-memory-unknown = Dit systeem zegt niet hoeveel geheugen de app gebruikt.
settings-developer-in-use = In gebruik
settings-developer-peak = Piek
settings-developer-heap = Heap
settings-developer-files-mapped = Gemapte bestanden
settings-developer-threads = Threads
settings-developer-give-back = Geheugen vrijmaken
settings-developer-released = { $before } naar { $after }
settings-developer-free-now = Nu vrijmaken
settings-developer-images-total = Afbeeldingen sinds de start
settings-developer-images-total-line = { $decodes } gedecodeerd, { $pixels } aan pixels uit { $disk } op schijf, { $ms } ms
settings-developer-loads = Paginaladingen
settings-developer-touring = Timen, { $at } van { $steps }
settings-developer-tour = Elke pagina timen
settings-developer-copy-report = Rapport kopiëren
settings-developer-col-page = Pagina
settings-developer-col-built = Gebouwd
settings-developer-col-painted = Getekend
settings-developer-col-settled = Klaar
settings-developer-col-calls = Calls, data
settings-developer-col-decodes = Decodes, tijd, pixels
settings-developer-col-items = Items
settings-developer-col-offscreen = Afbeeldingen buiten beeld
settings-developer-col-memory = Geheugen
settings-developer-load-no-images = { $page }, geen afbeeldingen
settings-developer-offscreen-of = { $offscreen } van { $total }
settings-developer-loads-empty = Open een pagina en hij verschijnt hier.
settings-developer-load-images-off = { $page }, afbeeldingen uit
settings-developer-load-frames = { $frames } frames getekend tijdens het laden; het langste gat tussen frames was { $gap }.
settings-developer-load-frames-timed-out = { $frames } frames getekend tijdens het laden; het langste gat tussen frames was { $gap }. Na 15 s gestopt met wachten op afbeeldingen.
settings-developer-built = Gebouwd
settings-developer-settled = Klaar
settings-developer-core-data = Data van de core
settings-developer-pixels = Gedecodeerde pixels
settings-developer-page-items = Items op de pagina
settings-developer-cached-images = Afbeeldingen al in geheugen
settings-developer-calls = Core-calls, traagste eerst
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  cache
settings-developer-call = { $name }  { $ms } ms  { $size }  core { $core }, naar QML { $qml }
settings-developer-decodes = Traagste decodes
settings-developer-decodes-line = { $count } decodes na elkaar op de afbeeldingsthread, { $span } van de eerste tot de laatste; { $requests } gevraagd, { $cached } al gedecodeerd, { $blocked } geblokkeerd
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } naar { $w }x{ $h }  { $size }
settings-developer-decodes-none = Niets gedecodeerd: elke afbeelding zat al in het geheugen.
settings-developer-images-were-off = Afbeeldingen stonden uit.
settings-developer-scene = Waar de pagina uit bestaat
settings-developer-scene-line = { $items } items, { $offscreen } buiten het venster; { $texts } teksten, { $shapes } vormen, { $icons } iconen; { $images } afbeeldingen, waarvan { $imagesOffscreen } buiten het venster met samen { $size }
settings-developer-copy-load = Deze lading kopiëren
settings-developer-tour-title = Elke pagina, afbeeldingen aan en uit
settings-developer-col-built-on = Gebouwd, afbeeldingen aan
settings-developer-col-built-off = Gebouwd, afbeeldingen uit
settings-developer-col-settled-on = Klaar, aan
settings-developer-col-settled-off = Klaar, uit
settings-developer-col-decodes-time = Decodes, tijd
settings-developer-col-data = Data
settings-developer-tour-peak = Piekgeheugen tijdens de ronde { $size }
settings-developer-events = Gebeurtenissen
settings-developer-event-rate = { $kind } { $count }/min, { $size }
settings-developer-events-filter = Filter op woorden, soort of onderdeel
settings-developer-event-plain = { $message }   (gewoon: { $plain })
settings-developer-copy-events = Gebeurtenissen kopiëren

## SettingsKeysTab

settings-keys-title = Toetsenbord
settings-keys-player = In de speler
settings-keys-player-around = Navigeren in de speler
settings-keys-around = Navigeren
settings-keys-anywhere = Overal

## KeyHelp

key-help-title = Sneltoetsen
key-help-group-playback = Afspelen
key-help-group-navigation = Navigatie
key-help-group-library = Bibliotheek
key-help-key-space = Spatie / K
key-help-key-left-right = Links / Rechts
key-help-key-ctrl-right = Ctrl+Rechts
key-help-key-backspace = Backspace
key-help-key-up-down = Omhoog / Omlaag
key-help-key-hold = Video ingedrukt houden
key-help-key-page = Page Up / Page Down
key-help-key-home-end = Home / End
key-help-key-escape = Esc
key-help-key-alt-left = Alt+Links
key-help-key-alt-right = Alt+Rechts
key-help-key-shift-f10 = Shift+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / of Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+Spatie
key-help-key-shift-space = Shift+Spatie
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = Afspelen of pauzeren
key-help-seek-5 = 5 s spoelen
key-help-seek-10 = 10 s spoelen
key-help-skip = Intro of outro overslaan, of 90 s verder
key-help-frame-step = Eén frame terug of vooruit
key-help-speed = Langzamer of sneller, in stappen van 0,25
key-help-normal-speed = Normale snelheid
key-help-volume = Volume 5 omhoog of omlaag
key-help-mute = Dempen
key-help-subtitles-toggle = Ondertitels aan/uit
key-help-subtitle-delay = Ondertitelvertraging 100 ms eerder of later
key-help-audio-delay = Audiovertraging 100 ms eerder of later
key-help-hold-speed = 2× snelheid zolang ingedrukt
key-help-screenshot = Screenshot opslaan in Pictures
key-help-episode = Volgende of vorige aflevering
key-help-chapter = Vorig of volgend hoofdstuk
key-help-start-end = Naar het begin of de outro
key-help-fullscreen = Volledig scherm
key-help-escape-player = Sluit wat open is, of verlaat volledig scherm, of verlaat de speler
key-help-toggle-list = Deze lijst tonen of verbergen
key-help-library-search = Bibliotheek en zoeken
key-help-search-page = Deze pagina doorzoeken
key-help-activity = Activiteit
key-help-settings = Instellingen
key-help-quit = Afsluiten
key-help-forward = Vooruit
key-help-escape-app = Sluit wat open is, of ga terug
key-help-context-menu = Het rechtsklikmenu
key-help-pick-card = Selecteer een kaart om op meerdere te werken
key-help-pick-range = Alle kaarten tot en met deze selecteren
key-help-pick-all = Alle zichtbare kaarten selecteren

## SettingsAboutTab

settings-about-title = Over
settings-about-update-failed = De update is niet afgerond. Probeer het opnieuw, of haal hem van de releasepagina.
settings-about-update-ready = { $version } staat klaar om te installeren.
settings-about-update-command = { $version } is beschikbaar. Werk bij met { $command }
settings-about-update-progress = { $headline }, { $detail }
settings-about-update-source = { $version } is beschikbaar. Deze kopie is uit de broncode gebouwd: pull en bouw opnieuw.
settings-about-update-elsewhere = { $version } is beschikbaar, zonder installer voor deze computer.
settings-about-version = Versie
settings-about-build = Anibeam { $build }
settings-about-whats-new = Wat is nieuw
settings-about-install = { $version } installeren
settings-about-setup = Introductie
settings-about-run-setup = Introductie opnieuw
settings-about-updates = Updates
settings-about-stable = Stabiel
settings-about-nightly = Nightly
settings-about-check-now = Nu controleren
settings-about-developer = Ontwikkelaarsopties
settings-about-credits = Credits
settings-about-usage = Gebruikslog
settings-usage-keep = Lokaal gebruikslog bijhouden
settings-usage-summary = { $days ->
    [one] { $days } dag
   *[other] { $days } dagen
}, { $events ->
    [one] { $events } vermelding
   *[other] { $events } vermeldingen
}
settings-usage-empty = Nog niets vastgelegd
settings-usage-download = Downloaden
settings-usage-filter = Gebruikslog (*.json)
settings-usage-send = Downloaden en versturen
settings-usage-clear = Leegmaken
settings-usage-clear-confirm = Gebruikslog leegmaken?
settings-usage-preview-title = Wat er wordt verstuurd
settings-usage-preview-send = Eenmalig versturen
settings-usage-saved = Opgeslagen in { $path }
settings-usage-sent = Gebruikslog verstuurd. Bedankt.
settings-usage-send-failed = Kon het gebruikslog niet versturen: { $error }
settings-usage-send-not-started = Kon het versturen niet starten. Het bestand staat in { $path }
settings-usage-cleared = Gebruikslog leeggemaakt
settings-about-ratings = Beoordelingen
settings-about-ratings-helper = Information courtesy of IMDb (https://www.imdb.com). Used with permission.
settings-about-series-helper = AniList en TVmaze. Afleveringsdetails en afbeeldingen van ani.zip, met gegevens van AniDB en TheTVDB. Overslaantijden van AniSkip.
settings-about-logos-credit = Transparante logo's met dank aan fanart.tv
settings-about-tmdb-credit = Dit product gebruikt de TMDB API, maar is niet goedgekeurd of gecertificeerd door TMDB.
settings-about-contribute = Bijdragen
settings-about-help-contribute = Helpen bijdragen
settings-about-help-translate = Helpen vertalen
settings-about-legal = Juridisch en credits
settings-about-licenses = Open-sourcelicenties
settings-about-privacy-policy = Privacybeleid
settings-about-link-website = Website
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = Speler
settings-tracking-title = Bijhouden
settings-tracking-behavior = Gedrag
settings-tracking-update-after-watching = Voortgang bijwerken na het kijken
settings-tracking-open-menu-on-add = Bijhoudmenu openen bij toevoegen aan bibliotheek
settings-tracking-show-airing-time = Uitzendtijd van volgende aflevering tonen
settings-connections-title = Verbindingen
settings-connections-tailnet-details = Tailnet-adressen en apparaten
settings-connections-open-advanced = Openen in Geavanceerd

## SettingsPluginsTab

settings-plugins-title = Plug-ins
settings-plugins-empty = Geen plug-ins geïnstalleerd
settings-plugins-languages = Talen
settings-plugins-language-progress = { $done } van { $total } vertaald
settings-plugins-language-changes =
    { $count ->
        [one] 1 woord gewijzigd
       *[other] { $count } woorden gewijzigd
    }
settings-plugins-language-problems =
    { $count ->
        [one] 1 fout in de bestanden
       *[other] { $count } fouten in de bestanden
    }
settings-plugins-open-folder = Talenmap openen
settings-browse-title = Ontdekken
settings-browse-discovery = Ontdekking
settings-browse-show-recommended = Aanbevolen voor jou tonen
settings-browse-airing = Nu uitgezonden
settings-appearance-datetime = Datum en tijd
settings-appearance-time-format = Tijdnotatie
settings-appearance-date-format = Datumnotatie
settings-appearance-format-system = Systeem
settings-appearance-time-24h = 24-uurs
settings-appearance-time-12h = 12-uurs
settings-storage-title = Gegevens en opslag
settings-security-title = Beveiliging en privacy
settings-advanced-title = Geavanceerd
settings-advanced-tailnet = Tailnet
settings-supporters-title = Supporters
settings-supporters-ways = Steun Anibeam
settings-supporters-coming-soon = Binnenkort
settings-supporters-contact = Community
settings-supporters-join-discord = Lid worden op Discord

## SettingsPlaybackTab

settings-playback-title = Afspelen
settings-playback-skip-intros = Intro's overslaan
settings-playback-skip-intros-tip = Springt vanzelf voorbij de opening als de timing bekend is. Een knop Ongedaan maken brengt je terug.
settings-playback-skip-outros = Outro's overslaan
settings-playback-skip-outros-tip = Springt vanzelf voorbij de eindmuziek en aftiteling als de timing bekend is. Een knop Ongedaan maken brengt je terug.
settings-playback-name-next = Titel volgende aflevering tonen
settings-playback-name-next-tip = Uitgeschakeld toont de knop voor de volgende aflevering tegen het einde alleen het nummer, om spoilers te vermijden.
settings-playback-crop-bars = Zwarte balken bijsnijden
settings-playback-crop-bars-tip = Haalt balken in de video weg zodat het beeld meer van je scherm vult. Er gaat niets van het echte beeld verloren.
settings-playback-languages = Talen
settings-playback-subtitle-languages = Ondertiteltalen
settings-playback-subtitle-languages-tip = Elke aflevering start met de eerste taal uit je lijst waar het bestand ondertitels voor heeft.
settings-playback-audio-languages = Audiotalen
settings-playback-audio-languages-tip = Elke aflevering start met de eerste gesproken taal uit je lijst die in het bestand zit.
settings-playback-language-more = Meer
settings-playback-language-up = { $language } omhoog
settings-playback-language-remove = { $language } weghalen
settings-playback-language-files = { $count ->
    [one] { $count } bestand: { $spellings }
   *[other] { $count } bestanden: { $spellings }
}
settings-playback-scan = Bibliotheek scannen
settings-playback-scan-tip = Leest welke ondertitel- en audiotalen je video's hebben, zodat je daaruit kunt kiezen. Wijzigt geen bestanden.
settings-playback-scan-stop = Scannen stoppen
settings-playback-discord = Toon op Discord wat je kijkt
settings-playback-discord-check-failed = Anibeam kon Discord nu niet controleren. Probeer het zo opnieuw.
settings-playback-discord-unavailable = Deze build heeft geen Discord-applicatie.
settings-playback-discord-connected = Verbonden met Discord
settings-playback-discord-not-connected = Niet verbonden
settings-playback-discord-no-discord = Geen Discord gevonden
settings-playback-discord-refused = Discord weigerde: { $reason }
discord-ask-wants = { $name } wil meekijken
discord-ask-start-room = Kamer starten
discord-ask-let-in = Binnenlaten
discord-ask-no = Nee
settings-playback-discord-blocked = Geblokkeerd op Discord
room-panel-discord = Op Discord
room-panel-discord-open = Open
room-panel-discord-invite = Alleen op uitnodiging
room-panel-control = Wie het afspelen bedient
room-panel-control-everyone = Iedereen
room-panel-control-host = Alleen de host
room-panel-control-about = Bepaalt wie voor de hele kamer kan afspelen, pauzeren en spoelen
room-panel-control-about-episode = Alleen de host kiest welke aflevering de kamer kijkt
settings-playback-advanced = Geavanceerd
settings-playback-my-mpv = Mijn mpv-instellingen gebruiken
settings-playback-no-mpv-conf = Geen mpv-instellingenbestand gevonden. Zet je opties in mpv.conf en zet dit dan aan.

## SliderRow

slider-row-spoken-unit = { $name }, in { $unit }
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = Accounts
settings-accounts-syncing = Je lijsten syncen
settings-accounts-synced = Lijsten gesynct
settings-accounts-lists = Je animelijsten
settings-accounts-progress = Voortgang
settings-accounts-main-list = Hoofdlijst
settings-accounts-local-lists = Lijsten op deze computer
settings-accounts-local-lists-helper =
    { $count ->
        [one] Eén serie heeft
       *[other] { $count } series hebben
    } alleen hier een status of score.
settings-accounts-nothing-to-move = Niets meer te verhuizen
settings-accounts-sync-now = Nu syncen
settings-accounts-move-on-hold = Naar In de wacht
settings-accounts-after-line = Dagen zonder een aflevering af te spelen
settings-accounts-days-unit = dagen

## SettingsAccountsTab: the phone app

settings-phone-online = Online
settings-phone-offline = Offline
settings-phone-untrusted = Geen toegang tot deze computer
settings-phone-stream = Afleveringen streamen
settings-phone-host-service = Hostdienst
settings-tailnet-home-network = Delen op thuisnetwerk
settings-phone-not-running = Draait niet
settings-phone-running = Draait
settings-phone-copy-command = Commando kopiëren
settings-phone-command-copied = Commando gekopieerd
settings-phone-nobody = Geen toegang: Tailscale meldt geen gebruiker voor dit apparaat
settings-phone-people = Personen
settings-phone-own-profile = Profiel van deze computer
settings-phone-person-own-devices =
    { $count ->
        [0] Deze computer
        [one] Deze computer en { $count } apparaat
       *[other] Deze computer en { $count } apparaten
    }
settings-phone-person-devices =
    { $count ->
        [one] { $count } apparaat
       *[other] { $count } apparaten
    }
settings-phone-devices = Apparaten op je tailnet
settings-phone-address-copied = Adres gekopieerd

## SettingsConnectionsTab: host

settings-host-title = Host
settings-computers-title = Computers
settings-computers-intro = Andere computers met Anibeam waarvan deze de bibliotheken leest. Voeg er een toe met het adres dat zijn Host-instellingen tonen.
settings-computers-address = Adres, zoals desk:8790
settings-computers-add = Toevoegen
settings-computers-none = Nog geen computers toegevoegd.
settings-computers-test = Testen
settings-computers-testing = Bezig met testen…
settings-computers-pair = Koppelen
settings-computers-forget = Vergeten
settings-computers-forget-question = { $name } niet meer lezen?
settings-computers-state-unread = Nog niet gelezen
settings-computers-state-online = Online · { $series } series · { $episodes } afleveringen
settings-computers-state-offline = Niet bereikbaar
settings-computers-state-pair-first = Koppel om te lezen
settings-computers-paired = Gekoppeld
settings-computers-unpaired = Koppel om te versturen en te bewerken
settings-computers-test-serving = { $name } deelt { $series } series en { $episodes } afleveringen met deze computer.
settings-computers-test-not-sharing = { $name } antwoordde maar deelt zijn bibliotheek niet: { $reason }
settings-computers-test-needs-pairing = Die computer antwoordt pas na koppelen. Koppel eerst.
settings-computers-test-refused = Die computer weigerde: { $reason }
settings-computers-test-unreachable = Kon geen verbinding maken: { $reason }
settings-computers-test-not-anibeam = Dat is geen Anibeam: { $reason }
settings-computers-pair-title = Koppelen met { $host }
settings-computers-pair-code = Controleer of { $host } deze code toont en kies dan Vertrouwen op beide computers.
settings-computers-pair-trust = Vertrouwen
settings-computers-pair-waiting = Wachten tot { $host } deze computer vertrouwt…
settings-computers-pair-done = Gekoppeld met { $host }.
settings-computers-pair-declined = De koppeling werd op de andere computer niet vertrouwd.
settings-computers-pair-failed = Kon niet koppelen met die computer: { $reason }
settings-computers-default = Standaard getoond
settings-computers-default-line = De bibliotheken die Bibliotheek en Start tonen als Anibeam opent.
library-picker-button = Bibliotheken tonen
library-picker-title = Getoonde bibliotheken
library-picker-here = Deze computer
library-picker-away = Niet bereikbaar, toont wat hij laatst had
library-picker-fallback = Getoond omdat geen andere bibliotheek gelezen kon worden
settings-host-switch = Je bibliotheek hosten voor andere apparaten
settings-host-starting = Starten
settings-host-stopping = Stoppen
settings-host-failed = Kon niet starten: { $reason }
settings-host-stop-failed = Kon niet stoppen: { $reason }
settings-host-failed-unknown = onbekende fout
settings-host-on-while-open = Host alleen zolang Anibeam open is
settings-host-running = Draait, ook na uitloggen en herstarten
settings-host-running-session = Draait alleen zolang je bent ingelogd
settings-host-reach = Apparaten die kunnen kijken
settings-host-reach-none = Nog geen andere apparaten op je tailnet

## SettingsAboutTab: the questions people ask most

settings-about-help = Hulp
settings-help-folders = Hoe moeten mijn mappen eruitzien?
settings-help-more = Iets anders?
settings-help-report = Probleem melden

## SettingsPlaybackTab: subtitles

settings-subtitles-title = Ondertitels
settings-subtitles-reset-done = Ondertitelstijl teruggezet naar standaard
settings-subtitles-size = Grootte
settings-subtitles-position = Positie
settings-subtitles-top = Boven
settings-subtitles-middle = Midden
settings-subtitles-bottom = Onder
settings-subtitles-styled = Opgemaakte ondertitels
settings-subtitles-styled-tip = Sommige ondertitels hebben hun eigen lettertypen, kleuren en groottes. Kies hoeveel je daarvan wilt houden.
settings-subtitles-as-made = Zoals gemaakt
settings-subtitles-as-made-tip = Precies zoals de maker ze heeft opgemaakt. Geen van je instellingen hierboven geldt.
settings-subtitles-size-only = Mijn grootte
settings-subtitles-size-only-tip = Behoudt de lettertypen en kleuren van de maker, met jouw grootte en positie.
settings-subtitles-mine = Mijn stijl
settings-subtitles-mine-tip = Gebruikt jouw lettertype, kleuren en grootte voor wat er gezegd wordt. Borden in beeld blijven zoals gemaakt.
settings-subtitles-font = Lettertype
settings-subtitles-font-default = Standaard
settings-subtitles-font-search = Zoek lettertypen
settings-subtitles-bold = Vet
settings-subtitles-text-colour = Tekstkleur
settings-subtitles-outline = Omlijning
settings-subtitles-outline-colour = Omlijningskleur
settings-subtitles-shadow = Schaduw
settings-subtitles-box = Achtergrondvak
settings-subtitles-start-over = Ondertitelstijl terugzetten
settings-subtitles-reset = Herstellen
privacy-hidden-name = Verborgen

## SettingsAboutTab: storage and backup

settings-data-backed-up = Back-up gemaakt in { $path }
settings-data-restore-finished = Herstel klaar
settings-data-images-removed =
    { $count ->
        [one] { $count } afbeelding weggehaald
       *[other] { $count } afbeeldingen weggehaald
    }
settings-data-summary = { $parts }.
settings-data-summary-folders =
    { $count ->
        [one] { $count } map toegevoegd
       *[other] { $count } mappen toegevoegd
    }
settings-data-summary-series = { $count } series aangemaakt
settings-data-summary-matches =
    { $count ->
        [one] { $count } koppeling toegepast
       *[other] { $count } koppelingen toegepast
    }
settings-data-summary-views =
    { $views ->
        [one] { $views } weergave
       *[other] { $views } weergaven
    } en { $episodes ->
        [one] { $episodes } afgekeken aflevering
       *[other] { $episodes } afgekeken afleveringen
    } samengevoegd
settings-data-summary-resume-points =
    { $count ->
        [one] { $count } hervatpunt samengevoegd
       *[other] { $count } hervatpunten samengevoegd
    }
settings-data-summary-accounts =
    { $count ->
        [one] { $count } lijstaccount geïmporteerd
       *[other] { $count } lijstaccounts geïmporteerd
    }
settings-data-summary-fixes =
    { $count ->
        [one] Opgeslagen correcties toegepast op { $count } bestand.
       *[other] Opgeslagen correcties toegepast op { $count } bestanden.
    }
settings-data-summary-unavailable =
    { $count ->
        [one] { $count } map is niet gevonden op deze computer.
       *[other] { $count } mappen zijn niet gevonden op deze computer.
    }
settings-data-summary-left-out = Weggelaten: { $fields }.
settings-data-backup = Back-up
settings-data-back-up-library = Back-up van de bibliotheek
settings-data-last-written = Laatst geschreven naar { $path }
settings-data-open-folder = Map openen
settings-data-private = Aanmeldingen meenemen, opgeslagen als platte tekst
settings-data-restore-from = Herstellen uit een back-up
settings-data-image-cache = Afbeeldingscache
settings-data-cache-unmeasured = De afbeeldingscache kon niet worden gemeten
settings-data-cache-size =
    { $count ->
        [one] { $size } in { $count } afbeelding
       *[other] { $size } in { $count } afbeeldingen
    }
settings-data-cache-empty = Geen afbeeldingen in cache
settings-data-remove-images =
    { $count ->
        [one] { $count } afbeelding weghalen?
       *[other] { $count } afbeeldingen weghalen?
    }
settings-data-files = Waar Anibeam zijn bestanden bewaart
settings-data-files-database = Bibliotheekdatabase
settings-data-files-data = Gegevens
settings-data-files-settings = Instellingen
settings-data-files-cache = Cache
settings-data-backup-filter = Anibeam-back-up (*.json)
settings-data-all-files-filter = Alle bestanden (*)
settings-data-backing-up = Back-up maken
settings-data-restoring = Herstellen

## SettingsLibraryTab

settings-library-title = Bibliotheek
settings-library-not-scanned = Nog niet gescand
settings-library-scan-nothing-changed = Niets veranderd
settings-library-scan-added = { $count } toegevoegd
settings-library-scan-changed = { $count } gewijzigd
settings-library-scan-removed = { $count } weggehaald
settings-library-scan-in-folder = { $folder }: { $what }
settings-library-tried-first = Als eerste geprobeerd
settings-library-tried-second = Als tweede geprobeerd
settings-library-tried-third = Als derde geprobeerd
settings-library-tried-fourth = Als vierde geprobeerd
settings-library-tried-nth = Als { $number }e geprobeerd
settings-library-folders = Mappen
settings-library-rescan-started = Opnieuw scannen gestart
settings-library-load-failed = Je mappen konden niet worden gelezen
settings-library-scanned = Gescand { $when }
settings-library-add-a-folder = Map toevoegen
settings-library-scan-all = Alles scannen
settings-library-scan-started = Scan gestart
settings-library-matching = Koppelen
settings-library-try-first = Eerst proberen
settings-library-check-matches = Koppelingen controleren
settings-library-show-hidden = Verborgen series tonen
settings-library-hidden-from-airing = Verborgen in Nu uitgezonden
settings-library-hidden-from-airing-empty = Nog niets
settings-library-show-again = Weer tonen
settings-hidden-airing-filter = Titels filteren
settings-hidden-airing-ended =
    { $count ->
        [one] Eén serie die niet meer wordt uitgezonden is van de lijst gehaald
       *[other] { $count } series die niet meer worden uitgezonden zijn van de lijst gehaald
    }
settings-library-calendar-feed = Uitzendtijden in een agenda
settings-library-calendar-file = Agendabestand
settings-library-path-copied = Pad gekopieerd
settings-library-open-folder = Map openen
settings-library-notifications = Meldingen
settings-library-shows = Series
settings-library-notify-new = Melding bij nieuwe afleveringen
settings-library-folder-added = Map toegevoegd, scannen

## SettingsAppearanceTab

settings-appearance-language = Taal
settings-appearance-title-language = Titels tonen in
settings-appearance-series-logos = Toon logo's in plaats van titels
settings-appearance-logo-language = Logotaal
settings-appearance-logo-language-titles = Zoals titels
settings-appearance-logo-language-english = Engels
settings-appearance-logo-language-japanese = Japans
settings-appearance-fanart-key = fanart.tv-sleutel
settings-appearance-fanart-key-placeholder = Persoonlijke sleutel
settings-appearance-fanart-key-saved = Sleutel opgeslagen
settings-appearance-fanart-key-removed = Sleutel weggehaald
settings-appearance-title-language-english = Engels
settings-appearance-language-system = Zoals het systeem ({ $language })
settings-appearance-text-smaller = Kleiner
settings-appearance-text-normal = Normaal
settings-appearance-text-large = Groot
settings-appearance-text-larger = Groter
settings-appearance-text-largest = Grootst
settings-appearance-title = Weergave
settings-appearance-mode = Modus
settings-appearance-mode-dark = Donker
settings-appearance-mode-light = Licht
settings-appearance-mode-system = Systeem
settings-appearance-theme-desktop = Bureaublad
settings-appearance-theme = Thema
settings-theme-create = Zelf maken
settings-theme-edit = Thema bewerken
settings-theme-name = Naam
settings-theme-default-name = Mijn thema
settings-theme-background = Achtergrond
settings-theme-accent = Accent
settings-theme-more = Meer kleuren
settings-theme-surface = Panelen
settings-theme-raised = Verhoogde panelen
settings-theme-lines = Lijnen
settings-theme-text = Tekst
settings-theme-text-dim = Gedempte tekst
settings-theme-red = Rood
settings-theme-orange = Oranje
settings-theme-yellow = Geel
settings-theme-green = Groen
settings-theme-teal = Blauwgroen
settings-theme-blue = Blauw
settings-theme-purple = Paars
settings-theme-hue = Tint
settings-theme-shade = Schakering
settings-theme-hex = Kleurcode
settings-theme-delete-ask = { $name } wissen?
settings-theme-taken-light = { $name } heeft al een lichte versie
settings-theme-taken-dark = { $name } heeft al een donkere versie
settings-theme-save-failed = Kon het thema niet opslaan
settings-appearance-app-icon = App-icoon
settings-appearance-icon-default = Standaard
settings-appearance-icon-default-name = Standaard app-icoon
settings-appearance-icon-dark = Donker
settings-appearance-icon-dark-name = Donker app-icoon
settings-appearance-size-motion = Grootte en beweging
settings-appearance-text-size = Tekstgrootte
settings-appearance-density = Dichtheid
settings-appearance-density-compact = Compact
settings-appearance-density-normal = Normaal
settings-appearance-density-comfortable = Ruim
settings-appearance-poster-size = Postergrootte
settings-appearance-poster-small = Klein
settings-appearance-poster-medium = Middel
settings-appearance-poster-large = Groot
settings-appearance-grid-display = Titels
settings-appearance-grid-compact = Op de poster
settings-appearance-grid-comfortable = Eronder
settings-appearance-out-now = Stijl van "Nu uit" bij Nu uitgezonden
settings-appearance-out-now-cards = Kaarten
settings-appearance-out-now-list = Lijst
settings-appearance-out-now-grid = Rastergrootte "Nu uit"
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = Beweging
settings-appearance-motion-full = Volledig
settings-appearance-motion-reduced = Verminderd

## FeedPage

feed-title = Feed
feed-aired = { $episode } uitgezonden { $when }
feed-downloaded = Bestand gedownload { $when }
feed-section-this-week = Deze week
feed-section-earlier = Eerder
feed-latest-out = Laatst uit { $when }
feed-section-coming-soon = Binnenkort
feed-this-week-count = { $count } deze week
feed-section-everything-else = Al het andere
feed-out-this-week = { $count } uit deze week
feed-nothing-scheduled = Nog niets gepland.
feed-next = Volgende: { $title } over { $countdown }
feed-nothing-new = Niets nieuws deze week.
feed-new-this-week =
    { $count ->
        [one] { $count } nieuwe aflevering deze week.
       *[other] { $count } nieuwe afleveringen deze week.
    }
feed-sort-recent = Recent uitgekomen
feed-sort-upcoming = Binnenkort
feed-failed-title = De feed is niet geladen
feed-empty-title = Hier staat nog niets
feed-add-folder = Map toevoegen
feed-airing-now = Nu uitgezonden

## RecommendedPage

recommended-title = Aanbevolen voor jou
recommended-ranked-minutes = { $minutes }m geleden geordend
recommended-ranked-hours = { $hours }u geleden geordend
recommended-ranked-days = { $days }d geleden geordend
recommended-scope-name = Aanbevolen uit
recommended-scope-all = Alles
recommended-scope-library = In bibliotheek
recommended-scope-list = Op lijst
recommended-ranking = Ordenen
recommended-rank-again = Opnieuw ordenen
recommended-no-scores-title = Geef eerst een paar series een score
recommended-no-list-title = Nog niets om van te leren
recommended-never-fitted-title = Je series rangschikken
recommended-nothing-left-title = Hier is niets meer

## MoveListsSheet

move-lists-moving =
    { $count ->
        [one] 1 serie naar { $site } verhuizen
       *[other] { $count } series naar { $site } verhuizen
    }
move-lists-score = score { $score }
move-lists-title = Verhuis je lijst naar { $site }
move-lists-head-show = Serie
move-lists-head-here = Op deze computer
move-lists-head-tracker = Nu op { $site }
move-lists-nothing = Niets
move-lists-not-on-list = Niet op je lijst
move-lists-not-now = Niet nu
move-lists-move =
    { $count ->
        [one] 1 serie verhuizen
       *[other] { $count } series verhuizen
    }

## StatsPage

stats-title = Stats
stats-month-jan = jan
stats-month-feb = feb
stats-month-mar = mrt
stats-month-apr = apr
stats-month-may = mei
stats-month-jun = jun
stats-month-jul = jul
stats-month-aug = aug
stats-month-sep = sep
stats-month-oct = okt
stats-month-nov = nov
stats-month-dec = dec
stats-nothing-yet = Nog niets
stats-ranked-episodes =
    { $count ->
        [one] { $count } afl.
       *[other] { $count } afl.
    }
stats-empty-title = Nog niets gekeken
stats-open-library = Bibliotheek
stats-hours-watched = uur gekeken
stats-episodes-label =
    { $count ->
        [one] aflevering
       *[other] afleveringen
    }
stats-series-finished = series afgerond
stats-none = Geen
stats-busiest-month = drukste maand
stats-by-month = Per maand
stats-month-hours = { $hours }u
stats-top-genres = Topgenres
stats-top-studios = Topstudio's
stats-seasons-watched = Gekeken seizoenen
stats-most-watched = Meest gekeken
stats-recap-title = Mijn animejaar
stats-recap-hours = uur
stats-recap-episodes = afleveringen
stats-recap-top-genre = topgenre
stats-save-image = Opslaan als afbeelding
stats-save-dialog-title = Terugblik opslaan
stats-save-filter-png = PNG-afbeelding (*.png)
stats-recap-saved = Terugblik opgeslagen
stats-recap-save-failed = Kon de terugblik niet opslaan
stats-score-distribution = Scoreverdeling
stats-average-score = Gemiddeld { $score }

## TrackerRow

tracker-row-connected = Gekoppeld als { $user }, gesynct { $when }
tracker-row-unknown-user = ?
tracker-row-never = nooit
tracker-row-waiting = Wacht tot je goedkeurt in de browser
tracker-row-not-connected = Niet gekoppeld
tracker-row-link = Koppelen
tracker-row-open-again = Opnieuw openen
tracker-row-open-again-tip = Open de inlogpagina opnieuw
tracker-row-disconnect = Ontkoppelen
tracker-row-disconnect-question = { $name } ontkoppelen? Je login wordt weggehaald.
tracker-row-secret-saved = Er is een client secret voor deze app opgeslagen.
tracker-row-remove-secret = Weghalen
tracker-row-secret-removed = Client secret weggehaald
tracker-row-add-secret = Client secret toevoegen
tracker-row-secret-placeholder = Client secret
tracker-row-save-connect = Opslaan en koppelen

## RemoveSheet

remove-unsubscribe-delete = Opzeggen en wissen
remove-unsubscribe-torrents = Opzeggen en torrents weghalen
remove-unsubscribe = Opzeggen
remove-delete-files = Weghalen en bestanden wissen
remove-torrents =
    { $count ->
        [one] De torrent weghalen
       *[other] Torrents weghalen
    }
remove-also-torrents =
    { $count ->
        [one] Ook de torrent weghalen
       *[other] Ook de { $count } torrents weghalen
    }
remove-also-torrents-keep-files =
    { $count ->
        [one] Ook de torrent weghalen en de bestanden bewaren
       *[other] Ook de { $count } torrents weghalen en de bestanden bewaren
    }
remove-also-trash = Ook { $where } naar de prullenbak verplaatsen
remove-files-default-where = wat de torrents downloadden

## NotesSheet

notes-title = Notities
notes-placeholder = Waar je bleef, wie het aanraadde, welke release je moet halen
notes-over-limit = { $count } tekens boven de limiet

## RecommendationCard

recommendation-card-available = Beschikbaar
recommendation-card-open-library = { $title } openen in je bibliotheek
recommendation-card-open-anilist = { $title } openen op AniList

## SearchField

search-field-placeholder = Zoek titels of mappen
search-field-hint = / of Ctrl+K
search-field-clear = Zoekopdracht wissen

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent }%
recommended-hover-hidden-tags =
    { $count ->
        [one] Past bij een verborgen tag die je leuk vindt
       *[other] Past bij { $count } verborgen tags die je leuk vindt
    }
recommended-hover-because = Omdat je keek

## PersonCard

person-card-unknown = Onbekend
person-card-role-main = Hoofdrol
person-card-role-supporting = Bijrol
person-card-role-background = Achtergrond
person-card-the-character = het personage
person-card-open = { $name } openen op AniList

## StatusDot

status-dot-on-list = Op je lijst: { $status }

## TrackerNudge

tracker-nudge-title = Afleveringen op je animelijst markeren terwijl je kijkt
tracker-nudge-connect-anilist = AniList koppelen
tracker-nudge-connect-mal = MyAnimeList koppelen
tracker-nudge-not-now = Niet nu

## RecommendedCard

recommended-card-spoken = { $title }, { $percent } procent voor jou
recommended-card-forecast = { $percent }%
recommended-card-in-library = In bibliotheek

## InlineConfirm

inline-confirm-keep = Houden

## Tokens

tokens-cube-watched-tracked = Gekeken, online bijgehouden
    .inline = gekeken, online bijgehouden
tokens-cube-watched-here = Hier gekeken, nog niet bijgehouden
    .inline = hier gekeken, nog niet bijgehouden
tokens-cube-on-disk = Op schijf
    .inline = op schijf
tokens-cube-downloading = Downloaden
    .inline = wordt gedownload
tokens-cube-missing = Ontbreekt
    .inline = ontbreekt
tokens-cube-error = Fout
    .inline = fout
tokens-cube-not-downloaded = Niet gedownload
    .inline = niet gedownload
tokens-cube-not-aired = Nog niet uitgezonden
    .inline = nog niet uitgezonden
tokens-cube-available = Beschikbaar
    .inline = beschikbaar
tokens-cube-picked = Gekozen om op te halen
    .inline = gekozen om op te halen
tokens-cube-already-on-disk = Al op schijf
    .inline = al op schijf
tokens-cube-no-release = Geen release
    .inline = geen release

## Card

card-not-interested = Niet interessant
card-no-poster = Geen poster
card-tag-new = Nieuw
card-tag-downloading = Downloaden
card-tag-hidden = Verborgen
place-on-host = Op { $device }
place-also-on-host = Ook op { $device }
place-on-hosts =
    { $count ->
        [one] Op { $count } computer
       *[other] Op { $count } computers
    }
place-also-on-hosts =
    { $count ->
        [one] Ook op { $count } computer
       *[other] Ook op { $count } computers
    }
downloads-target = Downloaden naar
downloads-target-here = Dit apparaat
frame-send-to-host = Naar { $device } sturen
frame-sending-to-host = Sturen naar { $device }
frame-sent-to-host = { $device } heeft je voortgang
frame-sent-to-host-copied = { $device } heeft de aflevering en je voortgang
send-to-host-title = { $episode } naar { $device } sturen
send-to-host-progress = Je voortgang
send-to-host-copy = Bestand kopiëren
send-to-host-send = Sturen
card-watched-of = { $watched } van { $total }
card-watched-of-estimate = { $watched } van { $total }+
card-watched = { $watched } gekeken
card-files =
    { $count ->
        [one] { $count } bestand
       *[other] { $count } bestanden
    }
card-predicted = voorspeld { $time }
card-countdown-days = { $days }d { $hours }u
card-countdown-hours = { $hours }u { $minutes }m
card-countdown-minutes = { $minutes }m
card-season-span = S{ $season } { $span }
card-episode-next = Aflevering { $number } hierna

## PagePlaceholder

page-placeholder-coming-soon = Binnenkort

## ErrorLine

error-line-hide-details = Details verbergen
error-line-details = Details
error-line-details-tip = Toon letterlijk wat er misging, en kopieer het
error-line-copied = Gekopieerd.

## Weergaven (apps/desktop/src/format.rs): tijden, aftellingen en duur

fmt-just-now = zojuist
fmt-now = nu
fmt-ago = { $span } geleden
fmt-in = over { $span }
fmt-seconds-short = { $n }s
fmt-minutes-short = { $n }m
fmt-hours-short = { $n }u
fmt-days-short = { $n }d
fmt-months-short = { $n }mnd
fmt-years-short = { $n }j
fmt-years-months-short = { $years }j { $months }mnd
fmt-countdown-days = { $d }d { $h }u { $m }m
fmt-countdown-hours = { $h }u { $m }m
fmt-countdown-days-seconds = { $d }d { $h }u { $m }m { $s }s
fmt-countdown-hours-seconds = { $h }u { $m }m { $s }s
fmt-countdown-minutes-seconds = { $m }m { $s }s
fmt-runtime-minutes = { $m } min
fmt-runtime-hours = { $h } u
fmt-runtime-hours-minutes = { $h } u { $m } min
fmt-episode = Aflevering
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = Afleveringen { $first } t/m { $through }

## apps/desktop/src/problem.rs: elke fout in gewone woorden, wat er gebeurde en wat je kunt doen

problem-report = Probeer het opnieuw. Blijft het gebeuren, meld het dan vanuit het activiteitenlog.
problem-try-later = Probeer het later opnieuw.
problem-torrent-unreachable = De torrentclient reageerde niet.
problem-torrent-unauthorized = De torrentclient weigerde de login.
problem-torrent-not-running = De torrentclient draait niet.
problem-torrent-missing = De torrentclient is niet geïnstalleerd.
problem-torrent-failed = De torrentclient kon dat niet doen.
problem-downloads-unreachable-next = Controleer of hij draait en of het adres klopt in Instellingen > Downloads.
problem-downloads-unauthorized-next = Controleer de gebruikersnaam en het wachtwoord in Instellingen > Downloads.
problem-downloads-not-running-next = Start hem vanuit Instellingen > Downloads.
problem-downloads-missing-next = Open Instellingen > Downloads om hem in te stellen.
problem-trash = { -app-name } kon de bestanden niet naar de prullenbak verplaatsen.
problem-trash-next = Controleer of de bestanden van jou zijn en de schijf niet alleen-lezen is.
problem-source-list = Die bronlijst werkte niet.
problem-source-list-next = Controleer het adres in Instellingen > Downloads > Bronlijsten.
problem-remote-unreachable = { $name } reageerde niet.
problem-remote-unreachable-next = De site is misschien offline. Probeer het later opnieuw, of doorzoek een andere bron.
problem-remote-unauthorized = { $name } weigerde de sleutel.
problem-remote-unauthorized-next = Werk de sleutel bij in Instellingen > Downloads > Bronlijsten.
problem-remote-failed = { $name } kon dat niet doen.
problem-remote-failed-next = Probeer het later opnieuw, of doorzoek een andere bron.
problem-provider-sign-in = { $name } weigerde de login van { -app-name }.
problem-provider-sign-in-next = Koppel het opnieuw in Instellingen > Accounts.
problem-provider-turned-away = { $name } weigerde { -app-name } toegang.
problem-provider-busy = { $name } heeft het nu druk.
problem-provider-busy-next = Wacht een minuut en probeer het dan opnieuw.
problem-provider-no-answer = { $name } reageerde niet.
problem-provider-no-answer-next = Controleer je internetverbinding en probeer het opnieuw.
problem-provider-trouble = { $name } heeft nu problemen.
problem-provider-trouble-next = Probeer het over een paar minuten opnieuw.
problem-provider-rejected = { $name } accepteerde dat niet.
problem-not-found = { -app-name } kon dat niet meer vinden.
problem-not-found-next = Het is misschien verwijderd. Probeer de pagina opnieuw te laden.
problem-invalid-next = Controleer het en probeer het opnieuw.
problem-unavailable = Die map is nu niet bereikbaar.
problem-unavailable-next = Sluit de schijf aan of controleer de map in Instellingen > Bibliotheek.
problem-not-connected = { $tracker } is niet gekoppeld.
problem-not-connected-next = Koppel het in Instellingen > Accounts.
problem-io = { -app-name } kon een bestand niet lezen of schrijven.
problem-io-next = Controleer of de schijf ruimte heeft en de map van jou is, en probeer het opnieuw.
problem-storage = { -app-name } kon je bibliotheek niet opslaan.
problem-storage-next = Controleer of de schijf ruimte heeft en probeer het opnieuw.
problem-keyring = De wachtwoordopslag van het systeem reageerde niet.
problem-keyring-next = Ontgrendel de sleutelbos van je bureaublad en probeer het opnieuw.
problem-unsupported = { -app-name } kan dat hier nog niet.
problem-version = Deze back-up komt van een nieuwere { -app-name }.
problem-version-next = Werk { -app-name } bij in Instellingen > Over, en importeer opnieuw.
problem-internal = Er ging iets mis binnen { -app-name }.
problem-downloading-next = Hij speelt zodra de download klaar is.
problem-refused-hidden = Die serie is verborgen.
problem-refused-hidden-next = Maak hem eerst zichtbaar vanaf zijn pagina.
problem-refused-no-match = Die serie is nog niet gekoppeld.
problem-refused-no-match-next = Koppel hem eerst bij Serie-info.
problem-refused-not-newer = Je lijst is al voorbij deze aflevering.
problem-refused-extra = Dat bestand is een extra, geen aflevering.
problem-refused-unmatched = Dat bestand hoort niet bij een aflevering.
problem-refused-unmatched-next = Corrigeer het vanaf de pagina van de serie, onder Correcties.
problem-refused-on-disk = Dat bestand staat alleen op deze computer.

## apps/desktop/src/library_view.rs: de sectietitels van de bibliotheek en het feit onder elke titel

library-view-airing = Loopt
library-view-no-date = Geen datum
library-view-type-tv = TV
library-view-type-movies = Films
library-view-type-extras = OVA, ONA en specials
library-view-type-music = Muziek
library-view-type-unknown = Onbekend
library-view-no-genre = Ongekoppeld
library-view-state-caught-up = Bij
library-view-state-in-progress = Bezig
library-view-state-not-started = Niet begonnen
library-view-next-episode = Volgende aflevering over { $span }
library-view-in-progress = { $count } bezig
library-view-not-started = { $count } niet begonnen
library-view-all-watched = Alles gekeken
library-view-on-disk =
    { $count ->
        [one] { $count } aflevering
       *[other] { $count } afleveringen
    } op schijf
library-view-dropped-on-disk =
    { $count ->
        [one] { $count } bestand
       *[other] { $count } bestanden
    } nog op schijf

## apps/desktop/src/dbus/notify.rs: de bureaubladmelding voor een nieuwe aflevering

notify-episode-out = Aflevering { $episode } van { $title } is uit
notify-click-open = Klik om het te openen in { -app-name }
notify-click-get = Klik om de afleveringen op te halen in { -app-name }
notify-get-episodes = Afleveringen ophalen

## apps/desktop/src/nowplaying.rs: de tweede regel van een mediawidget tijdens het afspelen

now-playing-show-episode = { $show }, { $episode }

## apps/desktop/src/dbus/inhibit.rs: waarom het scherm aan blijft

inhibit-reason = Een aflevering afspelen

## apps/desktop/src/bridge/door.rs: waarom een waarde van een pagina niet bruikbaar is

door-not-a-choice = { $value } is geen geldige keuze
door-tokens-op-empty = een tokens-op heeft tokens nodig
door-not-a-refine-op = { $value } is geen verfijn-op
door-limit-too-low = moet minstens 1 zijn, kreeg { $limit }
door-not-a-torrent-action = { $value } is geen torrentactie

## apps/desktop/src/bridge/shell.rs: de startmap bij de eerste start en de updatemelding

shell-starter-folder-failed = Kon { $folder } niet aanmaken: { $error }
shell-update-gone = { -app-name } { $version } is niet meer beschikbaar
privacy-show-content = Inhoud tonen
privacy-blurred-content = Verborgen inhoud, klik om te tonen
settings-privacy-title = Privacy
settings-privacy-mode = Persoonlijke gegevens vervagen
settings-find-privacy =
    .words = privacy streamermodus vervagen verbergen persoonlijke gegevens email naam tailscale apparaten ip mac adres pad opnemen
downloads-chip-client-private = Verbonden
frame-about-episode = Over de aflevering
frame-about-file = Over het bestand
frame-about-film = Over de film
about-episode-title = Titel
about-episode-file-name = Bestandsnaam
about-episode-folder = Map
about-episode-size = Grootte
about-episode-season = Seizoen
about-episode-no-season = Geen
about-episode-episode = Aflevering
about-episode-extra = Extra
about-episode-torrent = Torrent
settings-privacy-off = Zichtbaar
settings-privacy-on = Vervaagd

## Watch together (#846)

onboarding-step-together = Samen kijken
onboarding-step-host = Host
onboarding-title-together = Kijk met vrienden
onboarding-title-host = Kijk op je andere apparaten
onboarding-body-together = Start een kamer vanuit de speler en deel de code. Iedereen speelt zijn eigen kopie van de aflevering, terwijl afspelen, pauzeren en spoelen gelijk blijven.
onboarding-ready-together = Samen kijken
onboarding-ready-host = Host
onboarding-ready-host-on =
    { $count ->
        [0] Host aan, nog geen andere apparaten
        [one] { $count } apparaat kan kijken
       *[other] { $count } apparaten kunnen kijken
    }
onboarding-ready-host-pill = Aan
tour-home-title = Start
tour-home-body = Je startpunt. Ga verder waar je gebleven was en zie je bibliotheek in één oogopslag.
tour-open-library-title = Open je bibliotheek
tour-open-library-body = Klik op Bibliotheek in de linkerbalk om alles in je mappen te bekijken.
tour-library-tools-title = Filteren en sorteren
tour-library-tools-body = Doorzoek je bibliotheek, filter op kijkstatus of sorteer op titel, beoordeling en recente activiteit.
tour-open-airing-title = Bekijk Nu uitgezonden
tour-open-airing-body = Klik op Uitzending in de linkerbalk om het schema van dit seizoen te zien.
tour-airing-title = Dit seizoen uitgezonden
tour-airing-body = Bekijk lopende series, komende afleveringen en kies series om te volgen.
tour-open-downloads-title = Open Downloads
tour-open-downloads-body = Klik op Downloads in de linkerbalk om zoekopdrachten en abonnementen te beheren.
tour-downloads-title = Downloads
tour-downloads-body = Doorzoek je bronnen, volg lopende series voor automatische downloads en bekijk actieve overdrachten.
tour-together-title = Samen kijken
tour-together-body = Start wanneer je wilt een gesynchroniseerde Samen kijken-kamer met vrienden of sluit aan.
tour-open-settings-title = Open Instellingen
tour-open-settings-body = Klik onderaan de balk op Instellingen om Anibeam naar wens in te stellen.
tour-settings-appearance-title = Weergave
tour-settings-appearance-body = Kies je thema, donkere of lichte modus, dichtheid en taal.
tour-settings-library-title = Bibliotheekmappen
tour-settings-library-body = Voeg animemappen toe of verwijder ze en stel in hoe je bibliotheek wordt gescand.
tour-settings-tracking-title = Bijhouden
tour-settings-tracking-body = Koppel AniList of MyAnimeList zodat gekeken afleveringen automatisch worden gesynchroniseerd.
tour-settings-plugins-title = Plug-ins
tour-settings-plugins-body = Breid Anibeam altijd uit met optionele plug-ins. Je kunt aan de slag.
tour-click-hint = Klik op de gemarkeerde knop (of druk op Volgende)
tour-skip = Rondleiding overslaan
tour-next = Volgende
tour-done = Begrepen
settings-about-tour = Rondleiding
settings-about-run-tour = Rondleiding starten
onboarding-together-you = Jij
onboarding-together-code = Kamercode
onboarding-together-episode = Je serie, Aflevering 3
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = Je naam in kamers
onboarding-together-in-sync = Gelijk
onboarding-host-this-computer = Deze computer
onboarding-host-sharing = Delen via Tailscale
onboarding-host-sample-phone = Telefoon
onboarding-host-sample-laptop = Laptop
onboarding-host-get-tailscale = Tailscale downloaden
rail-room = Samen kijken (Ctrl+J)
rail-room-in = In een kamer om samen te kijken (Ctrl+J)
rail-join-room = Kamer betreden
rail-in-room = In een kamer
rail-support = Steun Anibeam
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = Samen kijken
player-chrome-room = Kamer, { $count ->
    [one] 1 persoon
   *[other] { $count } personen
}
player-chrome-back = Terug
player-chrome-previous = Vorige aflevering
player-chrome-no-previous = Geen vorige aflevering
player-chrome-no-next = Geen volgende aflevering
player-chrome-play = Afspelen
player-chrome-pause = Pauzeren
player-chrome-next = Volgende aflevering
player-chrome-mute = Dempen
player-chrome-unmute = Dempen opheffen
player-chrome-more = Meer
room-name-empty = Typ de naam die anderen in de kamer zien.
room-name-bad = Die naam werkt niet. Gebruik 1 tot 32 tekens.
room-error-not-found = Geen kamer met die code. Controleer hem bij wie hem stuurde; de kamer is misschien gesloten.
room-error-full = Die kamer is vol. Er passen 10 mensen in een kamer.
room-error-unreachable = Kon de kamerserver niet bereiken. Controleer je verbinding en probeer het opnieuw.
room-error-refused = De kamerserver weigerde het verzoek. Probeer het over een minuut opnieuw.
room-error-proto = Die kamer gebruikt een nieuwere versie van Samen kijken. Werk { -app-name } bij om mee te doen.
room-error-not-in-room = Je zit niet meer in die kamer. Start er een of doe opnieuw mee.
room-error-bad-code = Een kamercode is 6 letters en cijfers, zoals K7QM2X.
room-error-bad-relay = De kamerserver in Instellingen > Afspelen is geen geldig webadres. Pas het daar aan en probeer het opnieuw.
room-error-cannot-fetch = De host kan deze aflevering nu niet delen. Probeer het opnieuw als die weer in de kamer is.
room-error-needs-episode = Die kamerserver heeft een aflevering nodig om een kamer te starten. Start hem vanuit de speler.
room-error-not-host = Alleen de host kan wijzigen wie het afspelen bedient.
room-panel-title = Samen kijken
room-panel-close = Sluiten
room-panel-reconnecting = Opnieuw verbinden
room-panel-name-label = Je naam in kamers
room-panel-name-placeholder = Je naam
room-panel-name-start = Kamer starten
room-panel-name-join = Kamer binnengaan
room-panel-start = Een kamer starten
room-panel-join-label = Kamercode
room-panel-join = Meedoen
room-panel-code-label = Kamercode
room-panel-show-code = Kamercode tonen
room-panel-hide-code = Kamercode verbergen
room-panel-copy = Link kopiëren
room-panel-copy-code = Kamercode kopiëren
room-panel-qr-plain = Gewone QR-code tonen
room-panel-qr-soft = Gestileerde QR-code tonen
room-panel-link-copied = Kamerlink gekopieerd
room-panel-code-copied = Kamercode gekopieerd
room-panel-watching = { $series }, { $episode }
room-panel-open-episode = Aflevering openen
room-panel-people = { $count ->
    [one] 1 persoon
   *[other] { $count } personen
}
room-panel-host = Host
room-panel-you = Jij
room-panel-ready = Klaar
room-panel-opening = Openen
room-panel-missing = Heeft hem niet
room-panel-offset = Jouw verschuiving
room-panel-offset-earlier = Halve seconde eerder
room-panel-offset-later = Halve seconde later
room-panel-seconds = { $value } s
room-panel-suggested = De intro's wijzen op { $offset }
room-panel-use-suggested = Gebruiken
room-panel-leave = Kamer verlaten
room-panel-paste = Plakken en meedoen
room-panel-paste-none = Geen kamercode of link
room-panel-edit-name = Je naam wijzigen
room-panel-leave-question = Je bent geen host meer als je de kamer verlaat en terugkomt
room-panel-leave-confirm = Verlaten
room-panel-leave-stay = Blijven
room-panel-remove = Uit de kamer verwijderen
room-panel-remove-question = { $name } verwijderen?
room-panel-get-media = Aflevering ophalen
room-panel-downloading = Downloaden
room-panel-asking = Host vragen
room-panel-searching = Zoeken
room-panel-failed = Niet gelukt
room-panel-percent = { $percent }%
room-panel-left = nog { $time }
room-panel-route-swarm = Torrent van de host
room-panel-route-sources = Eigen bronnen
room-panel-route-seed = Seed van de host
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }, { $left }
room-panel-peers =
    { $count ->
        [one] { $count } peer, { $seeds } seedend
       *[other] { $count } peers, { $seeds } seedend
    }
room-panel-nothing-picked = Nog niets geselecteerd
room-panel-this-episode = Deze aflevering
room-panel-whole-show = Hele serie
room-panel-next-one = En de volgende
room-panel-next-three = En de volgende drie
room-panel-after-this = En alles hierna
room-panel-more-episodes = Meer afleveringen
room-panel-next-one-later = Volgende aflevering
room-panel-next-three-later = Volgende drie
room-panel-after-this-later = Alles hierna
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = { $ready } van { $total } klaar, { $percent }%
room-gate-start = Toch starten
room-gate-wait = Op iedereen wachten
room-gate-waiting = Wacht op iedereen
player-room-speed = De snelheid volgt de kamer
player-room-detach = Kamer niet meer volgen
player-room-resync = Opnieuw synchroniseren
player-room-host-controls = Alleen de host bedient het afspelen. Je kijkt zelf verder tot je opnieuw synchroniseert.
settings-find-room-name =
    .words = samen kijken kamer naam vrienden
settings-find-room-relay =
    .words = samen kijken kamer relay server
key-help-key-ctrl-j = Ctrl+J
key-help-room = Samen kijken
settings-playback-together = Samen kijken
settings-playback-room-name = Je naam in kamers om samen te kijken
settings-playback-room-name-placeholder = Je naam
settings-playback-room-relay = Kamerserver

## Pairing (#557)
pair-ask-wants = { $name } wil koppelen
pair-ask-trust = Vertrouwen
pair-ask-refuse = Weigeren
pair-ask-waiting = Wachten op { $name }. Tik daar op Vertrouwen.
pair-ask-paired = Gekoppeld met { $name }
settings-paired-title = Gekoppelde apparaten
settings-paired-none = Nog geen gekoppelde apparaten
settings-paired-since = Gekoppeld sinds { $date }
settings-paired-unpair = Ontkoppelen
onboarding-step-devices = Je apparaten
onboarding-title-devices = Kijk op je telefoon
onboarding-devices-payoff = Je hele bibliotheek op je telefoon, afgespeeld vanaf deze computer
onboarding-devices-paired = Gekoppeld met { $name }
onboarding-devices-share = Delen met mijn apparaten
onboarding-devices-step-open = Open Anibeam op je telefoon en ga naar Meer en dan Computer.
onboarding-devices-step-pair = Typ daar het adres van deze computer in en tik op Koppelen.
onboarding-devices-step-trust = Controleer of beide dezelfde code tonen en tik op beide op Vertrouwen.
onboarding-devices-your-phone = Je telefoon
onboarding-ready-devices = Je apparaten
onboarding-ready-devices-as = Gekoppeld met { $name }.
# Experimental section: profiles (#1785)
settings-section-experimental = Experimenteel
settings-about-experimental = Experimentele functies
settings-experimental-profiles = Profielen
settings-experimental-profile-devices =
    { $count ->
        [0] Geen apparaten
        [one] { $count } apparaat
       *[other] { $count } apparaten
    }
settings-experimental-profile-no-trackers = Geen trackers
settings-experimental-owner = Deze computer is van
settings-experimental-owner-nobody = Niemand gekozen
settings-find-experimental =
    .words = experimenteel profielen personen

usage-bar-legend = { $label } { $value }
