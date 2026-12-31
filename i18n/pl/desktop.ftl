# pl translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = Start
nav-library = Biblioteka
nav-airing = Teraz w emisji
nav-feed = Aktualności
nav-watching = Oglądam
nav-stats = Statystyki
nav-metadata = Informacje
nav-downloads = Pobrane
nav-settings = Ustawienia
nav-series = Serial
nav-player = Odtwarzacz
# The control panel of a linked TV (#1977)
nav-cast = Przesyłanie
nav-show = Serial
nav-recommended = Polecane

## StatusStrip

status-strip-errors = { $count ->
    [one] { $count } błąd
    [few] { $count } błędy
    [many] { $count } błędów
   *[other] { $count } błędu
}

## ScanSummary

scan-summary-nothing = Na razie nic tu nie ma
scan-summary-found = Znaleziono { $count ->
    [one] { $count } serial
    [few] { $count } seriale
    [many] { $count } seriali
   *[other] { $count } seriali
}, rozpoznano: { $recognised }
scan-summary-found-need = Znaleziono { $count ->
    [one] { $count } serial
    [few] { $count } seriale
    [many] { $count } seriali
   *[other] { $count } seriali
}, rozpoznano: { $recognised }, do dopasowania: { $need }
scan-summary-episodes = { $count ->
    [one] { $count } odcinek
    [few] { $count } odcinki
    [many] { $count } odcinków
   *[other] { $count } odcinka
} na dysku.
scan-summary-episodes-watched = { $count ->
    [one] { $count } odcinek
    [few] { $count } odcinki
    [many] { $count } odcinków
   *[other] { $count } odcinka
} na dysku, już obejrzane w { $tracker }: { $watched }.
scan-summary-title = Dodano folder
scan-summary-count-found = znaleziono
scan-summary-count-recognised = rozpoznano
scan-summary-count-need = do dopasowania
scan-summary-later = Później
scan-summary-match = Dopasuj { $count }
scan-summary-open-library = Otwórz bibliotekę

## UpdateNotice

update-notice-check-failed = Anibeam nie mógł sprawdzić aktualizacji. Sprawdź połączenie z internetem i spróbuj ponownie.
update-notice-up-to-date = Anibeam jest aktualny
update-notice-downloading = Pobieranie Anibeam { $version }
update-notice-ready = Anibeam { $version } jest gotowy
update-notice-failed = Aktualizacja nie powiodła się
update-notice-on-aur = Anibeam { $version } jest w AUR
update-notice-in-repo = Anibeam { $version } jest w repozytorium { $manager }
update-notice-out = Dostępny jest Anibeam { $version }
update-notice-out-titled = Dostępny jest Anibeam { $version } „{ $title }”
update-notice-progress = { $percent }%, { $got } z { $total } MB
update-notice-from-source = Ta kopia jest zbudowana ze źródeł: pobierz zmiany i przebuduj
update-notice-no-download = Brak pliku do pobrania dla tego komputera
update-notice-retry = Ponów
update-notice-update = Aktualizuj
update-notice-restart = Uruchom ponownie
update-notice-copied = Skopiowano
update-notice-copy = Kopiuj
update-notice-release-page = Strona wydania
update-notice-later = Później

## WhatsNew

whats-new-title = Co nowego
whats-new-got-it = Jasne
whats-new-github = Pełny dziennik zmian na GitHubie

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = d MMM HH:mm
activity-drawer-stage-library = Biblioteka
activity-drawer-stage-metadata = Metadane
activity-drawer-stage-trackers = Serwisy
activity-drawer-stage-franchise = Franczyza
activity-drawer-stage-playback = Odtwarzanie
activity-drawer-stage-store = Dane
activity-drawer-stage-system = System
activity-drawer-stage-downloads = Pobieranie
activity-drawer-level-info = Info
activity-drawer-level-warn = Ostrzeżenie
activity-drawer-level-error = Błąd
activity-drawer-copied-line = Skopiowano wiersz
activity-drawer-title = Aktywność
activity-drawer-copied = Skopiowano
activity-drawer-copy = Kopiuj
activity-drawer-clear-every = Wyczyść wszystkie wiersze
activity-drawer-copy-tip = Kliknij, aby skopiować wiersz
activity-drawer-fold = Zwiń
activity-drawer-empty-technical = Jeszcze nic nie zapisano.
activity-drawer-empty = Na razie nic do zgłoszenia. Tu pojawi się aktywność Anibeam.
activity-drawer-watched-one = Obejrzano odcinek { $episode }
activity-drawer-watched-run = Obejrzano odcinki od { $first } do { $last }
activity-drawer-watched-list = Obejrzano odcinki { $list }
activity-drawer-reached = Obejrzano do odcinka { $episode }
activity-drawer-moved = Przeniesiono do: { $list }
activity-drawer-out = Wyszedł odcinek { $episode }
activity-drawer-yesterday = Wczoraj
activity-drawer-log = Dziennik

## ActivityColumn

activity-column-episode-run = Odcinki { $first }-{ $last }
activity-column-episode-list = Odcinki { $list }
activity-column-downloads = { $count ->
    [one] { $count } pobranie
    [few] { $count } pobrania
    [many] { $count } pobrań
   *[other] { $count } pobrania
}
activity-column-batch = Paczka
activity-column-download = Pobranie
activity-column-name-batch = { $title }, paczka
activity-column-name-episode = { $title }, odcinek { $number }
activity-column-title = Aktywność
activity-column-down = pobieranie
activity-column-up = wysyłanie
activity-column-not-connected = { $client } nie jest połączony, więc Anibeam nie może pokazać jego pobrań.
activity-column-connect-again = Połącz ponownie
activity-column-downloading = Teraz pobierane
activity-column-fewer = Mniej
activity-column-more = I jeszcze { $count }
activity-column-nothing-downloading = Nic się nie pobiera.
activity-column-finished-today = Ukończone dziś
activity-column-today = Dziś
activity-column-today-empty = Wyszukiwania, pobrania i nowe subskrypcje pojawiają się tu na bieżąco.
activity-column-stopping = Zatrzymywanie
activity-column-starting = Uruchamianie
activity-column-start-tip = Zacznij pobierać
activity-column-stop-tip = Zatrzymaj pobieranie; pobrane dane zostają
activity-column-cancelling = Anulowanie
activity-column-cancel-all-tip = Anuluj te pobrania
activity-column-cancel-tip = Anuluj to pobranie
activity-column-size-of = { $got } z { $total }
activity-column-time-format = HH:mm
activity-column-left = Zostało { $time }
activity-column-waiting-peers = Czekam na peerów
activity-column-episodes-done = { $count ->
    [one] Gotowe { $done } z { $count } odcinka
    [few] Gotowe { $done } z { $count } odcinków
    [many] Gotowe { $done } z { $count } odcinków
   *[other] Gotowe { $done } z { $count } odcinka
}
activity-column-cube-skipped = Odcinek { $number }: pominięty
activity-column-cube-done = Odcinek { $number }: gotowy
activity-column-cube-progress = Odcinek { $number }: { $percent }%

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = Gotowe
frame-strip-progress = { $doing }, { $done } z { $total }
frame-strip-idle = Nic nie działa
frame-strip-time-format = HH:mm
frame-finish-sign-in = Najpierw dokończ logowanie do { $tracker }
frame-did-not-work = To nie zadziałało.
frame-could-not-open = Anibeam nie mógł tego otworzyć. Skopiuj i otwórz samodzielnie.
frame-copy = Kopiuj
frame-copied = Skopiowano
frame-status-refused = { $tracker } odrzucił aktualizację
frame-status-refused-why = { $tracker } odrzucił aktualizację: { $why }
frame-lists-refused = Nie udało się przenieść { $count ->
    [one] 1 serialu
    [few] { $count } seriali
    [many] { $count } seriali
   *[other] { $count } seriali
} do { $tracker }; zobacz dziennik aktywności
frame-lists-moved = Przeniesiono { $count ->
    [one] 1 serial
    [few] { $count } seriale
    [many] { $count } seriali
   *[other] { $count } seriali
} do { $tracker }
frame-notes-refused = { $tracker } nie mógł zapisać Twoich notatek
frame-notes-refused-why = { $tracker } nie mógł zapisać Twoich notatek: { $why }
frame-notes-saved = Zapisano notatki
frame-connected = Połączono z { $tracker } jako { $user }
frame-sign-in-stopped = Logowanie do { $tracker } zatrzymało się przed końcem.
frame-toast-hide-details = Ukryj szczegóły
frame-toast-details = Szczegóły
frame-toast-details-tip = Pokaż dokładnie, co poszło nie tak, i skopiuj to
frame-forward = Dalej
frame-copy-magnet = Kopiuj magnet
frame-copy-link = Kopiuj link do torrenta
frame-magnet-copied = Skopiowano magnet
frame-link-copied = Skopiowano link
frame-open-release-page = Otwórz stronę wydania
frame-open-folder = Otwórz folder
frame-copy-path = Kopiuj ścieżkę
frame-path-copied = Skopiowano ścieżkę
frame-mark-unwatched = Oznacz jako nieobejrzane od tego miejsca
frame-mark-watched = Oznacz jako obejrzane do tego miejsca
frame-copy-title = Kopiuj tytuł
frame-open-on-anilist = Otwórz w AniList
frame-list-home-online = Zmień to na każdej połączonej liście
frame-list-home-unmatched = Zapisane na tym urządzeniu: żaden serwis nie ma tego serialu
frame-list-home-not-carried = Zapisane na tym urządzeniu: Twój serwis nie ma tego serialu
frame-list-home-offline = Zapisane na tym urządzeniu, dopóki nie połączysz AniList lub MyAnimeList
frame-moving-to = Przenoszenie do: { $list }
frame-moved-to = Przeniesiono do: { $list }
frame-plan-added = Dodawanie { $title } do listy Planuję
frame-plan-listed = { $title } jest już na Twojej liście
frame-delete-watched = { $kind ->
    [film] Usuń obejrzane filmy
   *[episode] Usuń obejrzane odcinki
}
frame-delete-all = { $count ->
    [one] { $kind ->
        [film] Usuń film
       *[episode] Usuń odcinek
    }
    [few] { $kind ->
        [film] Usuń wszystkie { $count } filmy
       *[episode] Usuń wszystkie { $count } odcinki
    }
    [many] { $kind ->
        [film] Usuń wszystkie { $count } filmów
       *[episode] Usuń wszystkie { $count } odcinków
    }
   *[other] { $kind ->
        [film] Usuń wszystkie { $count } filmu
       *[episode] Usuń wszystkie { $count } odcinka
    }
}
frame-delete-all-unfollow =
    { $count ->
        [one] Usuń i przestań obserwować
        [few] Usuń wszystkie i przestań obserwować
        [many] Usuń wszystkie i przestań obserwować
       *[other] Usuń wszystkie i przestań obserwować
    }
frame-series-gone = Ten serial zniknął
frame-delete-none-watched = Brak obejrzanych odcinków { $title } na dysku
frame-delete-none = Nic z { $title } nie ma na dysku
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] { $count ->
            [one] { $count } obejrzany film
            [few] { $count } obejrzane filmy
            [many] { $count } obejrzanych filmów
           *[other] { $count } obejrzanego filmu
        }
       *[episode] { $count ->
            [one] { $count } obejrzany odcinek
            [few] { $count } obejrzane odcinki
            [many] { $count } obejrzanych odcinków
           *[other] { $count } obejrzanego odcinka
        }
    }
   *[no] { $kind ->
        [film] { $count ->
            [one] { $count } film
            [few] { $count } filmy
            [many] { $count } filmów
           *[other] { $count } filmu
        }
       *[episode] { $count ->
            [one] { $count } odcinek
            [few] { $count } odcinki
            [many] { $count } odcinków
           *[other] { $count } odcinka
        }
    }
}
frame-delete-extras = { $count ->
    [one] { $count } dodatek
    [few] { $count } dodatki
    [many] { $count } dodatków
   *[other] { $count } dodatku
}
frame-delete-and = { $first } i { $second }
frame-join-comma = { $first }, { $second }
frame-delete-heading = Usunąć z { $title }: { $what }?
frame-delete-base = Pliki i ich napisy zostaną przeniesione do kosza, więc możesz je stamtąd odzyskać. Ich torrenty zostaną usunięte z klienta torrentów, więc można je pobrać ponownie.
frame-delete-confirm = Przenieś do kosza
frame-delete-unfollow-base =
    { $count ->
        [one] Subskrypcja { $names } również zostanie usunięta, więc nowe odcinki przestaną się pobierać.
        [few] Subskrypcje { $names } również zostaną usunięte, więc nowe odcinki przestaną się pobierać.
        [many] Subskrypcje { $names } również zostaną usunięte, więc nowe odcinki przestaną się pobierać.
       *[other] Subskrypcje { $names } również zostaną usunięte, więc nowe odcinki przestaną się pobierać.
    }
frame-delete-unfollow-confirm = Usuń i przestań obserwować
frame-delete-downloading =
    { $kind ->
        [film] Film nadal się pobiera. Pobieranie zostanie zatrzymane, a nieukończony plik usunięty.
       *[episode] { $count ->
                [one] Odcinek { $episodes } nadal się pobiera. Pobieranie zostanie zatrzymane, a nieukończony plik usunięty.
                [few] Odcinki { $episodes } nadal się pobierają. Te pobierania zostaną zatrzymane, a ich nieukończone pliki usunięte.
                [many] Odcinki { $episodes } nadal się pobierają. Te pobierania zostaną zatrzymane, a ich nieukończone pliki usunięte.
               *[other] Odcinki { $episodes } nadal się pobierają. Te pobierania zostaną zatrzymane, a ich nieukończone pliki usunięte.
            }
    }
frame-delete-done = { $title }: { $what } w koszu
frame-delete-watched-done = { $count ->
    [one] { $count } odcinek
    [few] { $count } odcinki
    [many] { $count } odcinków
   *[other] { $count } odcinka
}, { $size }, w koszu
frame-delete-nothing = Nic do usunięcia
frame-fix-not-drafted = Poprawiono, ale nie udało się przygotować zgłoszenia
frame-fix-agent = Poprawiono. { $agent } to sprawdza, a zgłoszenie otworzy się, gdy skończy
frame-fix-opening = Poprawiono. Otwieranie zgłoszenia
frame-fix-not-saved = Nie udało się zapisać poprawki: { $error }
frame-fix-undone = { $count ->
    [one] { $count } plik znów odczytywany po nazwie
    [few] { $count } pliki znów odczytywane po nazwie
    [many] { $count } plików znów odczytywanych po nazwie
   *[other] { $count } pliku znów odczytywanego po nazwie
}
frame-fix-done = Poprawiono odczyt { $count ->
    [one] { $count } pliku
    [few] { $count } plików
    [many] { $count } plików
   *[other] { $count } pliku
}
frame-report-failed = Nie udało się przygotować zgłoszenia: { $error }
frame-report-untriaged = Zgłoszenie jest otwarte w przeglądarce, bez triażu. { $error }
frame-report-open = Zgłoszenie jest otwarte w przeglądarce, gotowe do wysłania
frame-downloads-not-read = Nie odczytano.

## Main.qml
start-failed-title = Twoja biblioteka się nie otworzyła
start-failed-locked = Anibeam nie ma uprawnień do zapisu w swoim folderze danych. Nadaj uprawnienia i spróbuj ponownie.
start-failed-full = Dysk jest pełny. Zwolnij trochę miejsca i spróbuj ponownie.
start-failed-unreadable = { -app-name } nie mógł odczytać swojej biblioteki. Spróbuj ponownie albo zgłoś wiersz poniżej.
start-failed-retry = Spróbuj ponownie
start-failed-quit = Zakończ
start-failed-copy = Kopiuj

## HomePage

home-title = Start
home-ago-minutes = { $count } min temu
home-ago-hours = { $count } godz. temu
home-ago-days = { $count } d temu
home-today = Dziś
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = d MMM
home-day-date-format = ddd d MMM
home-time-format = HH:mm
home-day-time-format = ddd HH:mm
home-no-date-yet = Jeszcze bez daty
home-unit-hours = h
home-unit-minutes = min
home-tile-season-span = S{ $season } { $span }
home-coming-up-title = Wkrótce
home-coming-feed = Kanał
home-coming-airing = Teraz w emisji
home-recently-aired = Niedawno wyemitowane
home-recently-aired-when = { $ago }, { $when }
home-recently-aired-meta = { $episode }, { $count } do obejrzenia
home-next-up-at = Następny, { $time }
home-unit-days-short = d
home-tile-estimated = szacunkowo
home-tile-not-out = jeszcze nie wyszło
home-tile-downloading = pobieranie
home-out-not-downloaded = Jeszcze nie pobrano
home-continue = Kontynuuj
home-continue-fact = Seriale w trakcie: { $count }
home-on-hold = Wstrzymane
home-on-hold-fact = Seriale do powrotu: { $count }
home-hero-open = Otwórz { $title }
home-hero-min-left = Zostało { $count } min
home-hero-previous = Poprzedni serial
home-hero-next = Następny serial
home-card-episode = Odc. { $number }
home-card-episode-season = S{ $season } odc. { $number }
home-card-episode-titled = { $episode }, { $title }
home-added = Ostatnio dodane
home-added-fact = Seriale dodane w ostatnich 2 tygodniach: { $count }
home-recommended = Polecane dla Ciebie
home-recommended-scope = Polecane z
home-recommended-all = Wszystko
home-recommended-in-library = W bibliotece
home-recommended-on-list = Na liście
home-fresh = Zacznij coś nowego
home-fresh-fact = Nierozpoczęte seriale: { $count }
home-failed-title = Start się nie wczytał

## Onboarding

onboarding-language = Język
onboarding-step-welcome = Witaj
onboarding-step-library = Biblioteka
onboarding-step-lists = Twoja lista
onboarding-step-downloads = Pobieranie
onboarding-step-ready = Gotowe
onboarding-group-setup = Konfiguracja
onboarding-scan-reading = Czytanie folderu
onboarding-scan-found =
    { $count ->
        [one] Znaleziono { $count } serial
        [few] Znaleziono { $count } seriale
        [many] Znaleziono { $count } seriali
       *[other] Znaleziono { $count } serialu
    }
onboarding-scan-starter-empty = Twój nowy folder jest na razie pusty
onboarding-scan-no-video = Nie znaleziono plików wideo. Upewnij się, że to właściwy folder.
onboarding-scan-your-shows = Twoich seriali
onboarding-scan-looking-up = Wyszukiwanie { $what }
onboarding-scan-looking-up-tally = Wyszukiwanie { $what } w tle, znaleziono { $posters } z { $count }
onboarding-scan-posters = Pobieranie plakatów
onboarding-scan-posters-tally = Pobieranie plakatów w tle, znaleziono { $posters } z { $count }
onboarding-scan-seasons = Szukanie powiązanych sezonów
onboarding-scan-seasons-tally = Szukanie powiązanych sezonów w tle, znaleziono { $posters } z { $count }
onboarding-choose-folder = Wybierz folder z anime
onboarding-step-later = Później
onboarding-skip-setup = Pomiń konfigurację
onboarding-title-welcome = Witaj w Anibeam
onboarding-title-library = Gdzie jest Twoje anime?
onboarding-title-lists = Połącz swoją listę anime
onboarding-title-downloads = Jak działa pobieranie
onboarding-title-ready = Wszystko gotowe
onboarding-title-later = { $count ->
    [1] Gotowe, jedna rzecz na później
    [2] Gotowe, dwie rzeczy na później
    [3] Gotowe, trzy rzeczy na później
   *[other] Gotowe, { $count } rzeczy na później
}
onboarding-body-welcome = Anibeam trzyma Twoje anime w jednym miejscu. Znajduje seriale na dysku, odtwarza je tutaj i na bieżąco aktualizuje AniList lub MyAnimeList, gdy oglądasz.
onboarding-body-library = Wybierz folder, w którym trzymasz seriale. Każdy podfolder staje się serialem z plakatem, odcinkami i postępem oglądania. Anibeam tylko czyta folder i nigdy nie przenosi ani nie zmienia nazw plików.
onboarding-body-lists = Zaloguj się raz, a każdy ukończony odcinek zostanie automatycznie oznaczony na Twojej liście. Logowanie odbywa się w przeglądarce, więc Anibeam nigdy nie widzi Twojego hasła.
onboarding-body-downloads = Obserwuj serial na stronie Pobrane, a nowe odcinki będą trafiać do biblioteki w miarę emisji. Potrzebne są do tego dwie rzeczy: źródło do przeszukiwania i klient torrentów do pobierania.
onboarding-skip-step = Na razie pomiń
onboarding-get-started = Zaczynamy
onboarding-open-app = Otwórz Anibeam
onboarding-continue = Dalej
onboarding-payoff-library = Twoja biblioteka
onboarding-payoff-plays = Wbudowany odtwarzacz
onboarding-payoff-list = Twoja lista, zsynchronizowana
onboarding-payoff-episodes = Automatyczne pobieranie
onboarding-films-too = Folder z filmami też działa: nazwij go Movies.
onboarding-choose-folder-button = Wybierz folder
onboarding-no-folder = Nie mam jeszcze folderu
onboarding-starter-where = Tworzy folder Anime w { $dir } i go dodaje.
onboarding-add-another = Dodaj kolejny folder
onboarding-shelf-more = więcej
onboarding-preview-show = Twój serial
onboarding-preview-finished = Obejrzano tu odcinek 3
onboarding-preview-on-list = Na Twojej liście: obejrzane 3
onboarding-search-title = Źródła pobierania
onboarding-search-tab-rss = Kanał wyszukiwania RSS
onboarding-search-tab-list = Lista źródeł
onboarding-search-rss-added = Dodano { $name } jako kanał wyszukiwania.
onboarding-search-terms-note = Warunki: Anibeam nie zawiera źródeł
onboarding-search-ready = { $count ->
    [one] { $count } źródło gotowe do wyszukiwania.
    [few] { $count } źródła gotowe do wyszukiwania.
    [many] { $count } źródeł gotowych do wyszukiwania.
   *[other] { $count } źródła gotowego do wyszukiwania.
}
onboarding-pipe-source = Kanał źródłowy
onboarding-pipe-client-auto = Wbudowany klient
onboarding-pipe-client-existing = Twój qBittorrent
onboarding-pipe-client-none = Tylko biblioteka lokalna
onboarding-pipe-library = Twoja biblioteka
onboarding-fetch-title = Klient torrentów
onboarding-fetch-auto = Niech zajmie się tym Anibeam
onboarding-fetch-recommended = Zalecane
onboarding-fetch-existing = Już używam qBittorrent
onboarding-fetch-none = Mam własne pliki
onboarding-ready-library = Biblioteka
onboarding-ready-library-series = { $count ->
    [one] { $count } folder
    [few] { $count } foldery
    [many] { $count } folderów
   *[other] { $count } folderu
}, seriale na razie: { $series }
onboarding-ready-library-empty = { $count ->
    [one] { $count } folder
    [few] { $count } foldery
    [many] { $count } folderów
   *[other] { $count } folderu
}, na razie pusto
onboarding-ready-library-scanning = { $count ->
    [one] { $count } folder
    [few] { $count } foldery
    [many] { $count } folderów
   *[other] { $count } folderu
}, skanowanie
onboarding-ready-lists = Twoja lista
onboarding-ready-lists-as = { $tracker }, jako { $user }
onboarding-ready-downloads = Pobieranie
onboarding-ready-downloads-sources = { $sources ->
    [0] Jeszcze brak źródeł
    [one] { $sources } źródło
    [few] { $sources } źródła
    [many] { $sources } źródeł
   *[other] { $sources } źródła
}
onboarding-ready-downloads-opens = Następnie otworzą się ustawienia pobierania
onboarding-ready-set-up = Skonfiguruj teraz

## Rail.qml

rail-home = Start
rail-library = Biblioteka
rail-airing = Emisja
rail-downloads = Pobrane
rail-settings = Ustawienia
rail-downloads-complete =
    { $count ->
        [one] Pobrane: { $count } subskrypcja jest kompletna
        [few] Pobrane: { $count } subskrypcje są kompletne
        [many] Pobrane: { $count } subskrypcji jest kompletnych
       *[other] Pobrane: { $count } subskrypcji jest kompletnych
    }
rail-settings-note = Ustawienia: { $note }

## FixSheet.qml

fix-kind-episode = Odcinek
fix-kind-opening = Opening
fix-kind-ending = Ending
fix-kind-preview = Zapowiedź
fix-kind-special = Specjal
fix-kind-other = Inne
fix-reads-season-episode = Sezon { $season }, odcinek { $number }
# An extra with its number: "Opening 2"
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name } nie mógł uruchomić poprawek. Naciśnij Zastosuj, aby spróbować ponownie.
fix-title = Popraw odczyt plików
fix-rescan = Przeskanuj folder
fix-rescan-started = Ponowne czytanie folderu
fix-filled-in = Uzupełniono
fix-fill-in = Uzupełnij
fix-column-file = Plik
fix-column-reads-as = Odczytany jako
fix-column-should-be = Powinien być
fix-fixed = Poprawiony
# The number field's placeholder for an episode, and for an extra that may have none
fix-number-placeholder = Nr
fix-index-placeholder = Brak
fix-keep = Zachowaj poprawkę
fix-leave-as-read = Zostaw ten plik tak, jak jest odczytany
fix-read-by-name = Znów odczytuj ten plik po nazwie
fix-report = Utwórz publiczne zgłoszenie na GitHub
fix-close-unapplied =
    { $count ->
        [one] Zamknąć bez zastosowania { $count } poprawki?
        [few] Zamknąć bez zastosowania { $count } poprawek?
        [many] Zamknąć bez zastosowania { $count } poprawek?
       *[other] Zamknąć bez zastosowania { $count } poprawki?
    }
fix-number-invalid = Najpierw popraw liczbę zaznaczoną na czerwono
fix-close-anyway = Zamknij mimo to
fix-keep-editing = Edytuj dalej
fix-apply-count =
    { $count ->
        [one] Zastosuj { $count } poprawkę
        [few] Zastosuj { $count } poprawki
        [many] Zastosuj { $count } poprawek
       *[other] Zastosuj { $count } poprawki
    }

## MatchPanel.qml

match-matched-to = Dopasowano do { $title }
match-applied = Zastosowano dopasowanie
match-found-tvmaze = Znaleziono serial w TVmaze
match-found-tmdb = Znaleziono w TMDB
match-found-anilist = Znaleziono w AniList
match-found-anilist-season = Znaleziono w AniList, sezon { $season }
match-found-mal = Znaleziono w MyAnimeList
# The sites a series is matched on, two at a time: "AniList and MyAnimeList"
match-sites-and = { $first } i { $next }
match-matched-on = Dopasowano w { $sites }
match-provider-silent = { $provider } nie odpowiedział
# The heading in a walk through several series, with "2 of 5"
match-title-walk = Dopasuj, { $walk }
match-title = Dopasuj
match-skip = Pomiń
match-refresh-info = Odśwież info
match-refreshing = Odświeżanie: { $title }
match-clear-confirm = Wyczyść: usuwa powiązanie i ustawioną liczbę odcinków
match-clear = Usuń dopasowanie
match-cleared = Usunięto dopasowanie
match-search-placeholder = Szukaj w { $provider }
match-link-tvmaze = Wklej link do TVmaze lub IMDb
match-link-tmdb = Wklej link do TMDB lub IMDb
match-link-anilist = Wklej link do AniList lub MyAnimeList
match-look-up = Znajdź
match-searching = Szukanie w { $provider }
match-type-more = Wpisz co najmniej dwie litery, aby przeszukać { $provider }.
match-no-results = Brak tytułów w { $provider }.
watching-on-disk = Na dysku
watching-on-anilist = Na AniList
watching-not-in-library = Nie ma w bibliotece
# $when is a relative time such as "3d ago"
watching-anilist-updated = AniList zaktualizowano { $when }
watching-airing = Emitowane
# $wait is a short countdown such as "2d 4h"
watching-next-in = Następny: { $title } za { $wait }
watching-episodes-waiting = Czekające odcinki
watching-up-to-date = Na bieżąco
watching-anilist-only = Tylko na AniList
watching-summary-waiting =
    { $count ->
        [one] { $count } serial ma czekające odcinki.
        [few] { $count } seriale mają czekające odcinki.
        [many] { $count } seriali ma czekające odcinki.
       *[other] { $count } seriali ma czekające odcinki.
    }
watching-caught-up = Wszystko nadrobione.
watching-start-watching = Zacznij oglądać
watching-play-next = Odtwórz następny
watching-open-on-anilist = Otwórz w AniList
watching-refreshing = Odświeżanie
watching-connect-title = AniList nie jest połączony
watching-connect-waiting = Czekam na przeglądarkę
watching-connect-anilist = Połącz AniList
watching-load-failed-title = Lista Oglądam się nie wczytała
watching-planning-failed-title = Lista Planuję się nie wczytała
watching-empty-title = Nic na liście Oglądam
watching-open-anilist = Otwórz AniList
watching-planning-on-disk = Na dysku: { $count }

## LibraryPage.qml

library-hidden =
    { $count ->
        [one] Ukryto { $count } serial
        [few] Ukryto { $count } seriale
        [many] Ukryto { $count } seriali
       *[other] Ukryto { $count } seriali
    }
library-hidden-sync-stops =
    { $count ->
        [one] Ukryto { $count } serial, a jego synchronizacja z serwisem jest wstrzymana
        [few] Ukryto { $count } seriale, a ich synchronizacja z serwisem jest wstrzymana
        [many] Ukryto { $count } seriali, a ich synchronizacja z serwisem jest wstrzymana
       *[other] Ukryto { $count } seriali, a ich synchronizacja z serwisem jest wstrzymana
    }
library-unhidden =
    { $count ->
        [one] Przywrócono { $count } serial, znów się synchronizuje
        [few] Przywrócono { $count } seriale, znów się synchronizują
        [many] Przywrócono { $count } seriali, znów się synchronizują
       *[other] Przywrócono { $count } seriali, znów się synchronizują
    }
library-undo = Cofnij
library-clearing-score =
    { $count ->
        [one] Usuwanie oceny { $count } serialu
        [few] Usuwanie ocen { $count } seriali
        [many] Usuwanie ocen { $count } seriali
       *[other] Usuwanie ocen { $count } seriali
    }
library-rating =
    { $count ->
        [one] Ocenianie { $count } serialu na { $score }
        [few] Ocenianie { $count } seriali na { $score }
        [many] Ocenianie { $count } seriali na { $score }
       *[other] Ocenianie { $count } seriali na { $score }
    }
# $list is the list's name, such as Watching
library-moving =
    { $count ->
        [one] Przenoszenie { $count } serialu do: { $list }
        [few] Przenoszenie { $count } seriali do: { $list }
        [many] Przenoszenie { $count } seriali do: { $list }
       *[other] Przenoszenie { $count } seriali do: { $list }
    }
library-rescanning =
    { $count ->
        [one] Ponowne skanowanie { $count } serialu
        [few] Ponowne skanowanie { $count } seriali
        [many] Ponowne skanowanie { $count } seriali
       *[other] Ponowne skanowanie { $count } seriali
    }
library-finding-matches =
    { $count ->
        [one] Szukanie dopasowania dla { $count } serialu
        [few] Szukanie dopasowania dla { $count } seriali
        [many] Szukanie dopasowania dla { $count } seriali
       *[other] Szukanie dopasowania dla { $count } seriali
    }
library-sort-last-viewed = Ostatnio oglądane
library-sort-downloaded = Ostatnio pobrane
library-sort-title = Tytuł
library-sort-progress = Postęp
library-sort-average-score = Średnia ocena
library-sort-my-score = Moja ocena
library-dir-a-to-z = A do Z
library-dir-z-to-a = Z do A
library-dir-oldest = Od najstarszych
library-dir-newest = Od najnowszych
library-dir-least-watched = Od najmniej obejrzanych
library-dir-most-watched = Od najbardziej obejrzanych
library-dir-lowest = Od najniższej
library-dir-highest = Od najwyższej
library-group-none = Brak
library-group-season = Sezon
library-group-type = Typ
library-group-genre = Gatunek
library-group-watch-state = Stan oglądania
library-empty-none = Biblioteka jest pusta
library-empty-scanning = { $count ->
    [1] Szukam filmów w folderze
   *[other] Szukam filmów w folderach
}
library-empty-nothing = { $count ->
    [1] W tym folderze nie ma jeszcze filmów
   *[other] W tych folderach nie ma jeszcze filmów
}
library-empty-missing = { $count ->
    [1] Tego folderu nie ma
   *[other] Tych folderów nie ma
}
library-empty-guide = Pierwsze kroki
library-empty-add-folder = Dodaj folder
library-empty-get = Znajdź coś do obejrzenia
library-empty-airing = Przeglądaj w emisji
library-empty-scan-again = Skanuj ponownie
library-empty-settings = Ustawienia biblioteki
library-empty-pick-folder = Wybierz folder dla biblioteki
library-tab-all = Wszystko
library-tab-series = Seriale
library-tab-movies = Filmy
library-tab-watched = Obejrzane
library-tab-hidden = Ukryte
library-tab-on-my-list = Na mojej liście
library-tab-health = Stan biblioteki
library-tab-stats = Statystyki
library-tab-fix-matches = Popraw dopasowania
library-count-movies =
    { $count ->
        [one] { $count } film
        [few] { $count } filmy
        [many] { $count } filmów
       *[other] { $count } filmu
    }
library-count-watched = Obejrzane: { $count }
library-count-hidden = Ukryte: { $count }
library-count-series =
    { $count ->
        [one] { $count } serial
        [few] { $count } seriale
        [many] { $count } seriali
       *[other] { $count } serialu
    }
library-title = Biblioteka
library-all-genres = Wszystkie gatunki
library-all-library = Cała biblioteka
library-search-placeholder = Szukaj tytułów lub folderów
library-sort = Sortuj
library-group = Grupuj
library-display = Wyświetlanie
library-grid-style = Styl siatki
library-grid-compact = Kompaktowy
library-grid-comfortable = Przestronny
library-franchises-together = Franczyzy razem
library-watched-shows = Obejrzane seriale
library-franchise-releases =
    { $count ->
        [one] 1 wydanie
        [few] { $count } wydania
        [many] { $count } wydań
       *[other] { $count } wydania
    }
library-franchise-meta = Franczyza
library-load-failed-title = Biblioteka się nie wczytała
library-no-matches = Brak wyników dla „{ $query }”
# $what is the tab: series, films, watched, hidden or shows
library-none-in-genre =
    { $what ->
        [series] Brak seriali z gatunku { $genre }
        [films] Brak filmów z gatunku { $genre }
        [watched] Brak obejrzanych seriali z gatunku { $genre }
        [hidden] Brak ukrytych seriali z gatunku { $genre }
       *[shows] Brak seriali z gatunku { $genre }
    }
library-none-here =
    { $what ->
        [series] Brak seriali
        [films] Brak filmów
        [watched] Brak obejrzanych seriali
        [hidden] Brak ukrytych seriali
       *[shows] Brak seriali
    }
library-clear-search = Wyczyść wyszukiwanie
library-show-all = Pokaż wszystko
library-picked = Wybrano: { $count }
library-pick-all = Wszystkie
library-pick-all-tip = Zaznacz wszystkie widoczne karty (Ctrl+A)
library-unhide = Pokaż
library-hide = Ukryj
library-rate = Oceń
library-rate-tip = Wystaw jedną ocenę każdemu wybranemu serialowi we wszystkich połączonych serwisach
library-needs-tracker = Wymaga połączonego serwisu i dopasowanego serialu
library-move-to-list = Przenieś na listę
library-rescan = Przeskanuj
library-find-match = Znajdź dopasowanie
library-find-match-tip = Szukaj dopasowania dla każdego wybranego bez dopasowania
library-all-matched = Każdy wybrany serial ma już dopasowanie

## MetadataPage.qml

metadata-title = Informacje
metadata-filter-all = Wszystko { $count }
metadata-filter-series = Seriale { $count }
metadata-filter-films = Filmy { $count }
metadata-filter-missing = Wcześniej śledzone { $count }
metadata-scan-started = Skanowanie ruszyło
# Complete's own sort
metadata-sort-added = Dodane
metadata-sort-season = Sezon
metadata-sort-a-to-z = A do Z
metadata-section-unmatched = Nierozpoznane
metadata-section-missing = Wcześniej śledzone
metadata-section-incomplete = Brakujące odcinki
metadata-section-empty = Nie pobrano
metadata-section-airing = Emitowane
metadata-section-complete = Kompletne
metadata-no-info = Jeszcze brak informacji
# A tile's state line, short: "5 of 7 aired", "9 of 12", "12 of 12 +2"; $expected may be "?"
metadata-state-aired = { $have } z { $aired } wyemit.
metadata-state-of = { $have } z { $expected }
metadata-state-of-extra = { $have } z { $expected } +{ $extra }
metadata-detail-none-aired = Żadnego z { $aired } wyemitowanych odcinków nie ma na dysku
metadata-detail-aired = { $have } z { $aired } wyemitowanych na dysku
metadata-detail-aired-missing = { $have } z { $aired } wyemitowanych na dysku, brakuje: { $missing }
metadata-detail-none = Żadnego z { $expected } odcinków nie ma na dysku
metadata-detail-missing = { $have } z { $expected } na dysku, brakuje: { $missing }
# The match panel's place in a walk through the series that need a match: "2 of 5"
metadata-walk-position = { $at } z { $total }
metadata-walk-done = To był ostatni
metadata-walk-left =
    { $count ->
        [one] Pozostał 1 w sekcji Nierozpoznane
        [few] Pozostały { $count } w sekcji Nierozpoznane
        [many] Pozostało { $count } w sekcji Nierozpoznane
       *[other] Pozostało { $count } w sekcji Nierozpoznane
    }
# $wait is a short countdown such as "2d 4h"
metadata-next-in = Następny za { $wait }
metadata-files-of = { $have } z { $expected }
metadata-files-on-disk = Pliki na dysku
metadata-forgot = Usunięto { $title }
metadata-refreshed-failed = Odświeżono: { $refreshed }, nie udało się: { $failed }
metadata-refreshed =
    { $count ->
        [one] Odświeżono { $count } serial
        [few] Odświeżono { $count } seriale
        [many] Odświeżono { $count } seriali
       *[other] Odświeżono { $count } seriali
    }
metadata-found =
    { $count ->
        [one] Znaleziono { $count } serial
        [few] Znaleziono { $count } seriale
        [many] Znaleziono { $count } seriali
       *[other] Znaleziono { $count } seriali
    }
metadata-found-some-left =
    { $count ->
        [one] Znaleziono { $count } serial, wciąż nierozpoznane: { $unmatched }
        [few] Znaleziono { $count } seriale, wciąż nierozpoznane: { $unmatched }
        [many] Znaleziono { $count } seriali, wciąż nierozpoznane: { $unmatched }
       *[other] Znaleziono { $count } seriali, wciąż nierozpoznane: { $unmatched }
    }
metadata-found-nothing = Nie znaleziono nic nowego, wciąż nierozpoznane: { $unmatched }
metadata-all-recognised = Każdy serial jest rozpoznany
metadata-count =
    { $count ->
        [one] { $count } serial
        [few] { $count } seriale
        [many] { $count } seriali
       *[other] { $count } serialu
    }
metadata-search-placeholder = Filtruj tytuły
metadata-find-rest = Znajdź resztę
metadata-find-rest-started = Wyszukiwanie folderów, których Anibeam jeszcze nie zna
metadata-find-rest-tip = Wyszukuje każdy nierozpoznany folder w serwisach z informacjami, w kolejności ustawionej w Ustawieniach
metadata-refresh-all = Odśwież wszystko
metadata-refresh-all-started = Aktualizowanie informacji o każdym serialu
metadata-refresh-all-tip = Pobiera ponownie informacje o każdym rozpoznanym serialu
metadata-crawling = Szukanie powiązań franczyzy
metadata-crawl-progress = { $done } z { $total }
metadata-load-failed-title = Informacje się nie wczytały
metadata-empty-scanned-title = W folderach jeszcze nic nie znaleziono
metadata-no-matches = Brak wyników dla „{ $query }”
# $filter is the filter's code from the core: Series, Movies or MissingFiles
metadata-nothing-under =
    { $filter ->
        [Series] Nic w Seriale
        [Movies] Nic w Filmy
        [MissingFiles] Nic w Brakujące
       *[other] Nic w { $filter }
    }
metadata-scan-all = Skanuj wszystko
metadata-add-folder = Dodaj folder
metadata-clear-search = Wyczyść wyszukiwanie
metadata-show-all = Pokaż wszystko
metadata-refreshing = Odświeżanie: { $title }
metadata-refresh-tip = Pobierz ponownie informacje o tym serialu
metadata-forget-armed = Usuń
metadata-forget-confirm-tip = Kliknij ponownie, aby usunąć ten serial i jego historię oglądania z Anibeam
metadata-forget-tip = Folderu nie ma już na dysku: usuń ten serial i jego historię z Anibeam

## AiringPage.qml

airing-title = Teraz w emisji
airing-sort-popular = Popularność
airing-sort-score = Ocena
airing-sort-trending = Na czasie
airing-sort-favourites = Ulubione
airing-sort-soonest = Następny odcinek
airing-sort-aired = Wyemitowane odcinki
airing-sort-episodes = Liczba odcinków
airing-sort-start = Data rozpoczęcia
airing-sort-duration = Długość odcinka
airing-sort-title = Tytuł
airing-dir-most-popular = Od najpopularniejszych
airing-dir-least-popular = Od najmniej popularnych
airing-dir-lowest = Od najniższej
airing-dir-highest = Od najwyższej
airing-dir-least-trending = Od najmniej na czasie
airing-dir-most-trending = Od najbardziej na czasie
airing-dir-fewest = Od najmniejszej
airing-dir-most = Od największej
airing-dir-soonest = Od najbliższych
airing-dir-latest = Od najpóźniejszych
airing-dir-oldest = Od najstarszych
airing-dir-newest = Od najnowszych
airing-dir-shortest = Od najkrótszych
airing-dir-longest = Od najdłuższych
airing-dir-a-to-z = A do Z
airing-dir-z-to-a = Z do A
# A season and its year; $season is the code Winter, Spring, Summer or Fall
airing-season =
    { $season ->
        [Winter] Zima { $year }
        [Spring] Wiosna { $year }
        [Summer] Lato { $year }
        [Fall] Jesień { $year }
       *[other] { $season } { $year }
    }
airing-ago-minutes = { $minutes } min temu
airing-ago-hours = { $hours } godz. temu
airing-ago-days = { $days } d temu
# $episode is the episode's name, such as "Episode 7"; $ago a time such as "2h ago"
airing-episode-out = { $episode } wyszedł { $ago }
airing-no-date = Jeszcze bez daty
airing-in-library = W bibliotece
airing-out-today =
    { $count ->
        [one] { $count } odcinek wyszedł dziś
        [few] { $count } odcinki wyszły dziś
        [many] { $count } odcinków wyszło dziś
       *[other] { $count } odcinka wyszło dziś
    }
airing-dismissed-one = { $title } już się tu nie pojawi
airing-dismissed =
    { $count ->
        [one] { $count } serial już się tu nie pojawi
        [few] { $count } seriale już się tu nie pojawią
        [many] { $count } seriali już się tu nie pojawi
       *[other] { $count } seriali już się tu nie pojawi
    }
airing-planned-already-one = { $title } jest już na Twojej liście
airing-planned-already-all = Wszystkie są już na Twojej liście
airing-planned =
    { $count ->
        [one] Dodawanie { $count } serialu do listy Planuję
        [few] Dodawanie { $count } seriali do listy Planuję
        [many] Dodawanie { $count } seriali do listy Planuję
       *[other] Dodawanie { $count } serialu do listy Planuję
    }
airing-planned-some-already =
    { $count ->
        [one] Dodawanie { $count } serialu do listy Planuję (już na niej: { $already })
        [few] Dodawanie { $count } seriali do listy Planuję (już na niej: { $already })
        [many] Dodawanie { $count } seriali do listy Planuję (już na niej: { $already })
       *[other] Dodawanie { $count } serialu do listy Planuję (już na niej: { $already })
    }
airing-play-next = Odtwórz następny
airing-plan-to-watch = Planuję obejrzeć
airing-get-more-episodes = Pobierz więcej odcinków
airing-get-episodes = Pobierz odcinki
airing-open-on-anilist = Otwórz w AniList
airing-not-interested = Nie interesuje
airing-not-interested-count = Nie interesuje: { $count }
airing-not-interested-tip = Seriale oznaczone jako nieinteresujące, w Ustawieniach
airing-refreshing = Odświeżanie
airing-pick-season = Wybierz inny sezon
airing-filter-all = Wszystko
airing-filter-lists = Na moich listach
airing-filter-library = W mojej bibliotece
airing-hide-lists = Ukryj moje listy
airing-hide-lists-tip = Pomiń seriale z Twoich list w AniList lub MAL
airing-hide-library = Ukryj moją bibliotekę
airing-hide-library-tip = Pomiń seriale, których odcinki masz
airing-out-now = Już wyszło
airing-out-last-day =
    { $count ->
        [one] { $count } odcinek w ostatnich 24 godzinach
        [few] { $count } odcinki w ostatnich 24 godzinach
        [many] { $count } odcinków w ostatnich 24 godzinach
       *[other] { $count } odcinka w ostatnich 24 godzinach
    }
airing-out-fewer = Mniej
airing-out-all = Wszystkie { $count }
airing-sort = Sortuj
airing-load-failed-title = Brak połączenia z AniList
airing-reading-title = Wczytywanie emitowanych seriali
airing-nothing-now = Teraz nic nie jest emitowane
airing-nothing-for = Nic w emisji w sezonie { $season }
airing-nothing-read = Jeszcze nic nie wczytano
airing-hides-empty-title = Wszystko tutaj ukrywają Twoje filtry
airing-lists-empty-title = Nic tutaj nie jest na Twoich listach
airing-library-empty-title = Nic tutaj nie jest w Twojej bibliotece
airing-show-everything = Pokaż wszystko
airing-picked = Wybrano: { $count }
airing-undo = Cofnij
airing-season-name =
    { $season ->
        [Winter] Zima
        [Spring] Wiosna
        [Summer] Lato
        [Fall] Jesień
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = ddd d MMM, HH:mm
episode-row-date-upcoming-format = ddd d MMM
episode-row-date-format = d MMM yyyy
episode-row-mark-unwatched-tip = { $state }. Kliknij, aby oznaczyć jako nieobejrzane od tego miejsca
episode-row-mark-watched-tip = { $state }. Kliknij, aby oznaczyć jako obejrzane do tego miejsca
episode-row-next-up = Następny
episode-row-versions =
    { $count ->
        [one] { $count } wersja
        [few] { $count } wersje
        [many] { $count } wersji
       *[other] { $count } wersji
    }
episode-row-versions-tip =
    { $count ->
        [one] Ten sam odcinek z { $count } wydania. Kliknij, aby wybrać, które ma się odtworzyć
        [few] Ten sam odcinek z { $count } wydań. Kliknij, aby wybrać, które ma się odtworzyć
        [many] Ten sam odcinek z { $count } wydań. Kliknij, aby wybrać, które ma się odtworzyć
       *[other] Ten sam odcinek z { $count } wydania. Kliknij, aby wybrać, które ma się odtworzyć
    }
episode-row-downloading = Pobieranie { $percent }%
episode-row-get = Pobierz odcinek
episode-row-predicted = Przewidywany
episode-row-extra = Dodatek
episode-row-resume = Wznów od { $time }

## EpisodeCubes.qml

episode-cubes-one = Jeden odcinek
episode-cubes-range =
    { $count ->
        [one] { $count } odcinek, od { $first } do { $last }
        [few] { $count } odcinki, od { $first } do { $last }
        [many] { $count } odcinków, od { $first } do { $last }
       *[other] { $count } odcinka, od { $first } do { $last }
    }
# $state is a cube state as it reads mid-sentence, the .inline form of a tokens-cube-* message.
episode-cubes-tip = Odcinek { $number }: { $state }

## EpisodesPane.qml

episodes-pane-extras =
    { $count ->
        [one] { $count } dodatek
        [few] { $count } dodatki
        [many] { $count } dodatków
       *[other] { $count } dodatku
    }
episodes-pane-unmatched =
    { $count ->
        [one] { $count } niedopasowany plik
        [few] { $count } niedopasowane pliki
        [many] { $count } niedopasowanych plików
       *[other] { $count } niedopasowanego pliku
    }
episodes-pane-on-disk = Na dysku
episodes-pane-not-on-disk = Nie ma na dysku
episodes-pane-season = S{ $season }
episodes-pane-get-tip = Pobierz odcinek { $number }
episodes-pane-none-on-disk = Brak odcinków na dysku
episodes-pane-get-episodes = Pobierz odcinki
episodes-pane-change-match = Zmień dopasowanie
episodes-pane-refreshing = Odświeżanie: { $title }

## ShowDetail.qml

show-detail-not-in-library = Tego folderu nie ma jeszcze w bibliotece. Gdy skanowanie go znajdzie, pojawią się tu jego plakat i odcinki.
show-detail-film-on-disk = Film jest na dysku.
show-detail-film-not-on-disk = Filmu nie ma jeszcze na dysku.
show-detail-complete-line = Emisja zakończona i wszystkie odcinki ({ $total }) są tutaj. Nic więcej nie przyjdzie, więc subskrypcja nie ma już nic do zrobienia.
show-detail-finished = Emisja zakończona.
show-detail-airing = W emisji.
show-detail-have-of-total = Tutaj: { $have } z { $total } odcinków.
show-detail-have =
    { $count ->
        [one] Tutaj: { $count } odcinek.
        [few] Tutaj: { $count } odcinki.
        [many] Tutaj: { $count } odcinków.
       *[other] Tutaj: { $count } odcinka.
    }
# $span is "Episode 7" or "Episodes 7 to 9"; $count is 1 for one episode, more for several
show-detail-next-predicted =
    { $count ->
        [one] { $span }: przewidywany za { $wait }.
        [few] { $span }: przewidywane za { $wait }.
        [many] { $span }: przewidywane za { $wait }.
       *[other] { $span }: przewidywane za { $wait }.
    }
show-detail-next-airs =
    { $count ->
        [one] { $span }: emisja za { $wait }.
        [few] { $span }: emisja za { $wait }.
        [many] { $span }: emisja za { $wait }.
       *[other] { $span }: emisja za { $wait }.
    }
# $list is the episode numbers, joined with commas
show-detail-missing =
    { $count ->
        [one] Brak odcinka { $list }.
        [few] Brak odcinków { $list }.
        [many] Brak odcinków { $list }.
       *[other] Brak odcinków { $list }.
    }
show-detail-missing-more = Brak odcinków { $list } i jeszcze { $more }.
show-detail-downloaded = Pobrano
show-detail-downloading = Pobieranie { $percent }%
show-detail-taken-adding = Wzięte przez regułę, dodawanie
show-detail-taken = Wzięte przez regułę
show-detail-left-out = Pominięte przez regułę
show-detail-subscribed-reading = Zasubskrybowano. qBittorrent czyta kanał.
show-detail-taken-moving = Reguła bierze { $taken } z { $releases ->
        [one] { $releases } wydania
        [few] { $releases } wydań
        [many] { $releases } wydań
       *[other] { $releases } wydania
    } w kanale; pobierane poniżej: { $moving }.
show-detail-taken-held = Reguła bierze { $taken } z { $releases ->
        [one] { $releases } wydania
        [few] { $releases } wydań
        [many] { $releases } wydań
       *[other] { $releases } wydania
    } w kanale; torrenty w kliencie: { $torrents }.
show-detail-taken-adding-line = Reguła bierze { $taken } z { $releases ->
        [one] { $releases } wydania
        [few] { $releases } wydań
        [many] { $releases } wydań
       *[other] { $releases } wydania
    } w kanale; qBittorrent { $taken ->
        [one] je dodaje.
       *[other] je dodaje.
    }
show-detail-feed-holds-nothing = Kanał nie ma jeszcze wydań. Pasujące wydania pobiorą się automatycznie, gdy się pojawią.
show-detail-nothing-fits = Nic w kanale nie pasuje jeszcze do reguły. Pasujące wydania pobiorą się automatycznie, gdy się pojawią.
show-detail-complete = Kompletne
show-detail-open-in-library = Otwórz w bibliotece
show-detail-feed-finds-nothing = Ten kanał nic nie znajduje
show-detail-feed-empty-query = Przeszukuje { $source } pod kątem „{ $query }”, co nie dało wyników, więc nic nowego nie może pasować do reguły. Krótsze wyszukiwanie zwykle daje wyniki; pominięte słowa mogą zostać w regule.
show-detail-feed-empty = Przeszukuje { $source }, co nie dało wyników, więc nic nowego nie może pasować do reguły. Krótsze wyszukiwanie zwykle daje wyniki; pominięte słowa mogą zostać w regule.
show-detail-feed-empty-earlier = qBittorrent wciąż pokazuje to, co znalazła wcześniejsza wersja tego kanału.
show-detail-repairing = Naprawianie
show-detail-repair = Napraw
show-detail-unsubscribe = Anuluj subskrypcję
show-detail-remove-torrents =
    { $count ->
        [one] Usuń torrent
        [few] Usuń { $count } torrenty
        [many] Usuń { $count } torrentów
       *[other] Usuń { $count } torrenta
    }
show-detail-searches = Wyszukuje
show-detail-quoted = „{ $words }”
show-detail-whole-feed = cały kanał
show-detail-from = Z
show-detail-rule = Reguła
show-detail-rule-unfollowable = Nie może pobierać nowych odcinków: źródło odpowiada na wyszukiwania, ale nie ma kanału
show-detail-rule-active = Aktywna
show-detail-keeps = Zostawia
show-detail-keeps-value = wydania z „{ $words }”
show-detail-drops = Odrzuca
# $words is the quoted words, joined with show-detail-or
show-detail-drops-value = wydania z { $words }
show-detail-or = { $first } lub { $second }
show-detail-last-took = Ostatnio wzięła
show-detail-saves-to = Zapisuje do
show-detail-folder = Folder
show-detail-in-the-feed = W kanale
show-detail-feed-reading = Czytanie kanału.
show-detail-feed-is-empty = Kanał jest pusty.
show-detail-read-again = Czytaj ponownie
show-detail-seeders =
    { $count ->
        [one] { $count } seeder
        [few] { $count } seederzy
        [many] { $count } seederów
       *[other] { $count } seedera
    }
show-detail-download = Pobierz
show-detail-torrents = Torrenty
show-detail-torrents-waiting = Czekam, aż qBittorrent doda to, co bierze reguła.
show-detail-torrents-none = Brak torrentów w kliencie dla tego folderu.
show-detail-episode-code = S{ $season }E{ $number }
show-detail-source-host = { $source } ({ $host })

## SeriesPage.qml

series-trackers-both = { $first } i { $second }
series-count-cleared = Wyczyszczono liczbę odcinków
series-count-set = Ustawiono liczbę odcinków: { $count }
series-held-one-undated = Odcinek { $first } jeszcze bez daty
series-held-range-undated = Odcinki { $first }-{ $last } jeszcze bez daty
# $when is a month and year (series-held-month-format) or a year alone
series-held-one-due = Odcinek { $first } spodziewany: { $when }
series-held-range-due = Odcinki { $first }-{ $last } spodziewane: { $when }
series-held-month-format = MMMM yyyy
series-fix-schedule = Odcinki i daty
series-fix-files = Pliki
series-fix-rescan-folder = Przeskanuj folder
series-fix-match = Dopasuj
series-find-match = Znajdź dopasowanie
series-rescan-show = Przeskanuj serial
series-open-in-show-info = Otwórz w Informacjach
# $kind is what the picks are: film, episode or file
series-delete-done =
    { $kind ->
        [film] { $count ->
            [one] { $count } film przeniesiono do kosza
            [few] { $count } filmy przeniesiono do kosza
            [many] { $count } filmów przeniesiono do kosza
           *[other] { $count } filmu przeniesiono do kosza
        }
        [episode] { $count ->
            [one] { $count } odcinek przeniesiono do kosza
            [few] { $count } odcinki przeniesiono do kosza
            [many] { $count } odcinków przeniesiono do kosza
           *[other] { $count } odcinka przeniesiono do kosza
        }
       *[file] { $count ->
            [one] { $count } plik przeniesiono do kosza
            [few] { $count } pliki przeniesiono do kosza
            [many] { $count } plików przeniesiono do kosza
           *[other] { $count } pliku przeniesiono do kosza
        }
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] { $count ->
            [one] { $count } film przeniesiono do kosza na { $device }
            [few] { $count } filmy przeniesiono do kosza na { $device }
            [many] { $count } filmów przeniesiono do kosza na { $device }
           *[other] { $count } filmu przeniesiono do kosza na { $device }
        }
        [episode] { $count ->
            [one] { $count } odcinek przeniesiono do kosza na { $device }
            [few] { $count } odcinki przeniesiono do kosza na { $device }
            [many] { $count } odcinków przeniesiono do kosza na { $device }
           *[other] { $count } odcinka przeniesiono do kosza na { $device }
        }
       *[file] { $count ->
            [one] { $count } plik przeniesiono do kosza na { $device }
            [few] { $count } pliki przeniesiono do kosza na { $device }
            [many] { $count } plików przeniesiono do kosza na { $device }
           *[other] { $count } pliku przeniesiono do kosza na { $device }
        }
    }
series-delete-picked =
    { $kind ->
        [film] { $count ->
            [one] Wybrano { $count } film.
            [few] Wybrano { $count } filmy.
            [many] Wybrano { $count } filmów.
           *[other] Wybrano { $count } filmu.
        }
        [episode] { $count ->
            [one] Wybrano { $count } odcinek.
            [few] Wybrano { $count } odcinki.
            [many] Wybrano { $count } odcinków.
           *[other] Wybrano { $count } odcinka.
        }
       *[file] { $count ->
            [one] Wybrano { $count } plik.
            [few] Wybrano { $count } pliki.
            [many] Wybrano { $count } plików.
           *[other] Wybrano { $count } pliku.
        }
    }
series-delete-move-picked =
    { $kind ->
        [film] { $count ->
            [one] Przenieś { $count } film do kosza
            [few] Przenieś { $count } filmy do kosza
            [many] Przenieś { $count } filmów do kosza
           *[other] Przenieś { $count } filmu do kosza
        }
        [episode] { $count ->
            [one] Przenieś { $count } odcinek do kosza
            [few] Przenieś { $count } odcinki do kosza
            [many] Przenieś { $count } odcinków do kosza
           *[other] Przenieś { $count } odcinka do kosza
        }
       *[file] { $count ->
            [one] Przenieś { $count } plik do kosza
            [few] Przenieś { $count } pliki do kosza
            [many] Przenieś { $count } plików do kosza
           *[other] Przenieś { $count } pliku do kosza
        }
    }
series-delete-move-picked-on =
    { $kind ->
        [film] { $count ->
            [one] Przenieś { $count } film do kosza na { $device }
            [few] Przenieś { $count } filmy do kosza na { $device }
            [many] Przenieś { $count } filmów do kosza na { $device }
           *[other] Przenieś { $count } filmu do kosza na { $device }
        }
        [episode] { $count ->
            [one] Przenieś { $count } odcinek do kosza na { $device }
            [few] Przenieś { $count } odcinki do kosza na { $device }
            [many] Przenieś { $count } odcinków do kosza na { $device }
           *[other] Przenieś { $count } odcinka do kosza na { $device }
        }
       *[file] { $count ->
            [one] Przenieś { $count } plik do kosza na { $device }
            [few] Przenieś { $count } pliki do kosza na { $device }
            [many] Przenieś { $count } plików do kosza na { $device }
           *[other] Przenieś { $count } pliku do kosza na { $device }
        }
    }
series-delete-click = Kliknij pliki do usunięcia.
series-delete-move = Przenieś do kosza
series-delete-move-on = Przenieś do kosza na { $device }
series-pick-none = Odznacz wszystko
series-pick-all = Zaznacz wszystko
series-rescan-started = Ponowne skanowanie ruszyło
series-rated = Oceniono na { $score }
series-rated-cleared = Usunięto ocenę
series-score-not-saved = Nie udało się zapisać oceny.
series-still-downloading-plays = { $episode } wciąż się pobiera. Odtworzy się, gdy pobieranie się zakończy.
series-open-downloads = Otwórz Pobrane
series-format-series = Serial
series-tracker-refused = { $tracker } odrzucił aktualizację
series-tracker-refused-why = { $tracker } odrzucił aktualizację: { $why }
series-tracker-check-accounts = { $list }. Sprawdź połączenie w Ustawieniach, w sekcji Konta.
series-watched-up-to = Obejrzane do: { $episode }
series-unwatched-from = Nieobejrzane od: { $episode }
series-undo = Cofnij
series-play-downloading = Pobieranie odcinka { $number }
series-play-downloading-unnumbered = Pobieranie odcinka
series-play-continue = Kontynuuj
series-play-again = Obejrzyj ponownie
series-play-continue-episode = Kontynuuj odcinek { $number }
series-play-next-season = Kontynuuj od następnego sezonu
series-play-again-from = Obejrzyj ponownie od odcinka { $number }
series-play-episode = Odtwórz odcinek { $number }
series-stop-rewatching = Zakończ powtarzanie
series-page-not-tracked = Nieśledzony
series-not-tracked-on-disk =
    { $count ->
        [one] Nieśledzony, { $count } odcinek na dysku
        [few] Nieśledzony, { $count } odcinki na dysku
        [many] Nieśledzony, { $count } odcinków na dysku
       *[other] Nieśledzony, { $count } odcinka na dysku
    }
series-watched = Obejrzane: { $count }
series-watched-of = Obejrzano { $watched } z { $total }
series-watched-of-estimate = Obejrzano { $watched } z { $total }+
series-facts-episodes-estimate =
    { $count ->
        [one] { $count }+ odcinek
        [few] { $count }+ odcinki
        [many] { $count }+ odcinków
       *[other] { $count }+ odcinka
    }
series-facts-each = po { $runtime }
series-facts-on-disk = Na dysku: { $count }
series-facts-details = Szczegóły
series-facts-hide-details = Ukryj szczegóły
series-next = Następny: { $episode }
series-episodes-downloading =
    { $count ->
        [one] { $count } odcinek się pobiera
        [few] { $count } odcinki się pobierają
        [many] { $count } odcinków się pobiera
       *[other] { $count } odcinka się pobiera
    }
series-all-watched = Wszystko obejrzane
series-no-poster = Brak plakatu
# $span is "Episode 7" or "Episodes 7 to 9"
series-next-season-span = S{ $season } { $span }
series-next-predicted = { $span } przewidywany na { $date }, za { $wait }
series-next-date-format = ddd d MMM
series-next-airs =
    { $count ->
        [one] { $span }: emisja za { $wait }
        [few] { $span }: emisja za { $wait }
        [many] { $span }: emisja za { $wait }
       *[other] { $span }: emisja za { $wait }
    }
series-downloading-episodes =
    { $count ->
        [one] Pobieranie { $count } odcinka
        [few] Pobieranie { $count } odcinków
        [many] Pobieranie { $count } odcinków
       *[other] Pobieranie { $count } odcinka
    }
series-downloading-film = Pobieranie
series-count-season-ends = Sezon { $season } kończy się na odcinku { $number }
series-count-ends = Kończy się na odcinku { $number }
series-count-gave-way = Ustawiłeś liczbę odcinków na { $count }; to już nie obowiązuje
# $line is what the user set, the parts joined with ", "
series-count-set-by-you = { $line }, ustawione przez Ciebie
series-change = Zmień
series-get-episodes = Pobierz odcinki
series-your-score = Twoja ocena { $score }
series-rate = Oceń
series-page-average-score = Średnia ocena { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = Głosy: { $votes }
series-page-mal = MyAnimeList { $score }
series-add-to-list = Dodaj do listy
series-page-rewatched =
    { $count ->
        [one] Obejrzane ponownie { $count } raz
        [few] Obejrzane ponownie { $count } razy
        [many] Obejrzane ponownie { $count } razy
       *[other] Obejrzane ponownie { $count } razy
    }
series-your-notes = Twoje notatki
series-studio = Studio
series-open-anilist = Otwórz w AniList
series-open-mal = Otwórz w MyAnimeList
series-add-notes = Dodaj notatki
# $sites is AniList, MyAnimeList, or both
series-unhide = Pokaż
series-show-title-text = Pokaż tytuł jako tekst
series-show-logo = Pokaż logo
series-hide = Ukryj
series-hidden-toast = { $title } jest tu ukryty, a Anibeam przestaje go synchronizować z AniList i MyAnimeList
series-unhidden-toast = { $title } wrócił i znów się synchronizuje
series-quick-fix = Szybka poprawka
series-film = Film
series-film-watched = Obejrzany
series-film-not-started = Jeszcze nie obejrzany
series-film-mark-watched = Oznacz jako obejrzany
series-film-mark-unwatched = Oznacz jako nieobejrzany
series-episodes = Odcinki
series-extras = Openingi, endingi i więcej
series-extras-openings = Openingi
series-extras-endings = Endingi
series-extras-previews = Zapowiedzi i zwiastuny
series-extras-specials = Specjale
series-extras-other = Inne
# $kind is one of the series-extras- names above
series-extras-group = { $kind }, { $count }
series-extra-files = Dodatkowe pliki
series-synopsis = Opis
series-other-titles = Inne tytuły
series-less = Mniej
series-more = Więcej
series-match = Dopasuj
series-naming-title = Nazwy, które pasują
series-fix-how-files-read = Popraw odczyt plików
series-characters = Postacie
series-related-filling = AniList wciąż uzupełnia dane.
series-stills-hide = Ukryj miniatury
series-stills-show = Pokaż miniatury
series-tab-seasons = Sezony i powiązane
series-seasons = Sezony
series-relations = Powiązane
series-seasons-here = Jesteś tutaj
series-relations-joins = Powiązane z tytułem { $title }
series-seasons-none = Brak sezonów i powiązanych tytułów na AniList
series-tags = Tagi
series-hide-spoilers = Ukryj spoilery
series-spoilers = Spoilery
series-all-tags = Wszystkie tagi
series-tag = { $name }, { $rank }%
series-recommendations = Polecane
series-relation-owned = W Twojej bibliotece
series-relation-unreleased = Jeszcze niewydane
series-relation-on-anilist = Na AniList
series-score-saved = Zapisano ocenę
series-score-cleared = Usunięto ocenę

## GetShow.qml

get-show-the-client = klient torrentów
get-show-group-batch = paczka { $group }
get-show-run = { $first }-{ $last }
# $list is the episode numbers and runs (get-show-run), joined with commas
get-show-episodes =
    { $count ->
        [one] Odcinek { $list }
        [few] Odcinki { $list }
        [many] Odcinki { $list }
       *[other] Odcinki { $list }
    }
# The same, in the middle of a sentence
get-show-episodes-inline =
    { $count ->
        [one] odcinek { $list }
        [few] odcinki { $list }
        [many] odcinki { $list }
       *[other] odcinki { $list }
    }
get-show-sending-to = Wysyłanie do: { $client }
get-show-go =
    { $count ->
        [one] Pobierz { $count } odcinek
        [few] Pobierz { $count } odcinki
        [many] Pobierz { $count } odcinków
       *[other] Pobierz { $count } odcinka
    }
get-show-go-replace =
    { $count ->
        [one] Pobierz { $count } odcinek i zastąp
        [few] Pobierz { $count } odcinki i zastąp
        [many] Pobierz { $count } odcinków i zastąp
       *[other] Pobierz { $count } odcinka i zastąp
    }
get-show-go-subscribe =
    { $count ->
        [one] Pobierz { $count } odcinek i subskrybuj
        [few] Pobierz { $count } odcinki i subskrybuj
        [many] Pobierz { $count } odcinków i subskrybuj
       *[other] Pobierz { $count } odcinka i subskrybuj
    }
get-show-go-replace-subscribe =
    { $count ->
        [one] Pobierz { $count } odcinek, zastąp i subskrybuj
        [few] Pobierz { $count } odcinki, zastąp i subskrybuj
        [many] Pobierz { $count } odcinków, zastąp i subskrybuj
       *[other] Pobierz { $count } odcinka, zastąp i subskrybuj
    }
get-show-subscribe = Subskrybuj nowe odcinki
get-show-nothing-new = Nic nowego do pobrania
get-show-pick-episode = Wybierz odcinek
# $episodes is get-show-episodes-inline
get-show-replace-off = Wyłączone. Wybrane pliki dla { $episodes } są pomijane, bo są już w Twojej bibliotece. Włącz, aby je zastąpić.
get-show-replace-on = Obecne pliki dla { $episodes } zostaną przeniesione do kosza, gdy nowe pobrania się zakończą.
# $episodes is get-show-episodes
get-show-replace-on-the-way =
    { $count ->
        [one] { $episodes } pobiera się teraz: to pobieranie zostanie anulowane, a jego częściowe pliki trafią do kosza.
        [few] { $episodes } pobierają się teraz: te pobrania zostaną anulowane, a ich częściowe pliki trafią do kosza.
        [many] { $episodes } pobierają się teraz: te pobrania zostaną anulowane, a ich częściowe pliki trafią do kosza.
       *[other] { $episodes } pobierają się teraz: te pobrania zostaną anulowane, a ich częściowe pliki trafią do kosza.
    }
get-show-replace-on-the-way-remote =
    { $count ->
        [one] { $episodes } pobiera się teraz: to pobieranie zostanie anulowane, a jego częściowe pliki zostaną na stałe usunięte na komputerze, na którym działa { $client }.
        [few] { $episodes } pobierają się teraz: te pobrania zostaną anulowane, a ich częściowe pliki zostaną na stałe usunięte na komputerze, na którym działa { $client }.
        [many] { $episodes } pobierają się teraz: te pobrania zostaną anulowane, a ich częściowe pliki zostaną na stałe usunięte na komputerze, na którym działa { $client }.
       *[other] { $episodes } pobierają się teraz: te pobrania zostaną anulowane, a ich częściowe pliki zostaną na stałe usunięte na komputerze, na którym działa { $client }.
    }
get-show-kind-on-demand = Uruchamiane, gdy wyszukiwanie go potrzebuje
get-show-kind-rss-search = Wyszukiwanie RSS
get-show-kind-rss-feed = Kanał RSS
get-show-kind-json-search = Wyszukiwanie JSON
get-show-kind-indexer-search = Wyszukiwanie w indekserze
get-show-ready = Gotowe
get-show-running = Działa
get-show-not-running = Nie działa
get-show-switched-off = Wyłączone
get-show-show-releases = Pokaż wydania
get-show-show-releases-on = Pokaż wydania z { $name }
get-show-try-again = Spróbuj ponownie
get-show-searching = Szukanie
get-show-searching-source = Szukanie w { $name }
get-show-searching-elapsed = { $label }, { $seconds } s
get-show-releases =
    { $count ->
        [one] { $count } wydanie
        [few] { $count } wydania
        [many] { $count } wydań
       *[other] { $count } wydania
    }
get-show-releases-covered =
    { $count ->
        [one] { $count } wydanie, obejmuje { $cover } z { $total } odcinków
        [few] { $count } wydania, obejmują { $cover } z { $total } odcinków
        [many] { $count } wydań, obejmują { $cover } z { $total } odcinków
       *[other] { $count } wydania, obejmują { $cover } z { $total } odcinków
    }
get-show-on-your-list = Na Twojej liście
get-show-plan-to-watch = Planuję obejrzeć
get-show-on-your-list-tip = Jest na Twojej liście
get-show-plan-to-watch-tip = Dodaj do listy Planuję
get-show-open-series-tip = Strona serialu: szczegóły, odcinki i odtwarzanie
get-show-about = O serialu
get-show-about-tip = Strona serialu: fabuła, powiązane tytuły i zwiastun
get-show-next-in = Odcinek { $number } za { $wait }
get-show-airing = Emitowany
get-show-finished = Zakończony
get-show-total-episodes = Odcinki: { $count }
get-show-downloading-episodes =
    { $count ->
        [one] Pobieranie { $count } odcinka
        [few] Pobieranie { $count } odcinków
        [many] Pobieranie { $count } odcinków
       *[other] Pobieranie { $count } odcinka
    }
get-show-downloading-torrents =
    { $count ->
        [one] Pobieranie { $count } torrenta
        [few] Pobieranie { $count } torrentów
        [many] Pobieranie { $count } torrentów
       *[other] Pobieranie { $count } torrenta
    }
get-show-in-library = W Twojej bibliotece
get-show-not-in-library = Nie ma w Twojej bibliotece
get-show-downloading = Pobieranie
get-show-stop-all = Zatrzymaj wszystko
get-show-start-all = Uruchom wszystko
get-show-stop-all-tip = Zatrzymaj każde pobieranie tego serialu; to, co już jest, zostaje
get-show-start-all-tip = Uruchom ponownie każde pobieranie tego serialu
get-show-cancel-all = Anuluj wszystko
get-show-cancel-all-tip = Anuluj każde pobieranie tego serialu i przenieś to, co zapisały, do kosza
get-show-cancel-all-tip-remote = Anuluj każde pobieranie tego serialu i usuń to, co zapisały, na stałe na komputerze, na którym działa { $client }
get-show-sources = Dostępne źródła
get-show-check-again = Sprawdź ponownie
get-show-check-again-tip = Pyta każdego dostawcę uruchamianego na żądanie, czy działa. Niczego nie uruchamia.
get-show-search-source = Szukaj w { $name }
get-show-release-list = Każde wydanie jako lista
get-show-your-library = Twoja biblioteka
get-show-library-on-disk = { $have } z { $total } na dysku
get-show-library-downloading = Pobieranie: { $count }
get-show-library-nothing = Jeszcze nic
get-show-row-batch = { $group }, paczka
get-show-batch-unlisted = odcinki niewymienione, cały serial po tytule, jeden torrent
get-show-nothing-new-picked = Nie wybrano nic nowego
get-show-nothing-picked = Nic nie wybrano
get-show-pick-provider = Wybierz dostawcę
# $groups is the release groups, joined with get-show-and
get-show-plan-line = { $episodes } od { $groups } z { $source }.
get-show-and = { $first } i { $second }
# Where $device is a computer's name.
get-show-not-on-host = Nie ma na { $device }
get-show-host-has =
    { $count ->
        [one] { $device } ma już { $episodes }.
        [few] { $device } ma już { $episodes }.
        [many] { $device } ma już { $episodes }.
       *[other] { $device } ma już { $episodes }.
    }
get-show-library-has =
    { $count ->
        [one] Twoja biblioteka ma już { $episodes }.
        [few] Twoja biblioteka ma już { $episodes }.
        [many] Twoja biblioteka ma już { $episodes }.
       *[other] Twoja biblioteka ma już { $episodes }.
    }
get-show-together = razem
get-show-torrents-unit =
    { $count ->
        [one] torrent
        [few] torrenty
        [many] torrentów
       *[other] torrenta
    }
get-show-replace = Zastąp odcinki, które już masz
get-show-sequential = Pobieraj po kolei
get-show-sequential-on = Włączone: każdy nowy torrent pobiera części od początku, więc pierwsze odcinki kończą się najpierw i możesz oglądać, gdy reszta się pobiera. W sumie trochę wolniej.
get-show-sequential-off = Wyłączone: klient pobiera części w kolejności, w jakiej oferuje je rój.
get-show-rolling = Pobieranie stopniowe
get-show-rolling-on = Włączone: teraz pobierze się { $count } odc., a ukończenie jednego uruchamia następny.
get-show-rolling-on-delete = Włączone: teraz pobierze się { $count } odc., a ukończenie jednego uruchamia następny. Obejrzane odcinki są usuwane automatycznie.
get-show-rolling-off = Wyłączone: każdy wybrany odcinek pobiera się od razu.
get-show-follow-off = Wyłączone: nowe odcinki pojawiają się tu jako braki i nic nie pobiera się automatycznie.
get-show-follow-no-feed = { $source } nie ma kanału do obserwowania, więc nowe odcinki nie mogą się z niego pobierać automatycznie.
get-show-follow-pick-group = Najpierw wybierz grupę: subskrypcja obserwuje jedną grupę i jakość.
get-show-follow-batch-only = { $group } ma tu tylko paczkę, więc nie ma kanału pojedynczych odcinków do subskrypcji.
# $feed is the release group and its quality
get-show-follow-on = Włączone: kanał dla { $feed } z { $source }. Nowe odcinki pobierają się automatycznie, gdy się pojawią.
get-show-confirm =
    { $count ->
        [one] { $episodes } pobiera się teraz. Zastąpienie anuluje to pobieranie i przeniesie jego częściowe pliki do kosza.
        [few] { $episodes } pobierają się teraz. Zastąpienie anuluje te pobrania i przeniesie ich częściowe pliki do kosza.
        [many] { $episodes } pobierają się teraz. Zastąpienie anuluje te pobrania i przeniesie ich częściowe pliki do kosza.
       *[other] { $episodes } pobierają się teraz. Zastąpienie anuluje te pobrania i przeniesie ich częściowe pliki do kosza.
    }
get-show-confirm-remote =
    { $count ->
        [one] { $episodes } pobiera się teraz. Zastąpienie anuluje to pobieranie i na stałe usunie jego częściowe pliki na komputerze, na którym działa { $client }.
        [few] { $episodes } pobierają się teraz. Zastąpienie anuluje te pobrania i na stałe usunie ich częściowe pliki na komputerze, na którym działa { $client }.
        [many] { $episodes } pobierają się teraz. Zastąpienie anuluje te pobrania i na stałe usunie ich częściowe pliki na komputerze, na którym działa { $client }.
       *[other] { $episodes } pobierają się teraz. Zastąpienie anuluje te pobrania i na stałe usunie ich częściowe pliki na komputerze, na którym działa { $client }.
    }
get-show-confirm-go = Anuluj i zastąp
get-show-state-error = Błąd
get-show-state-files-missing = Brak plików
get-show-state-stopped = Zatrzymane
get-show-state-waiting-peers = Czekam na peerów
get-show-state-metadata = Pobieranie metadanych
get-show-state-queued = W kolejce
get-show-state-checking = Sprawdzanie plików
get-show-state-allocating = Rezerwowanie miejsca
get-show-state-moving = Przenoszenie plików
get-show-state-waiting = Czeka
get-show-a-batch = Paczka
get-show-no-group = Brak grupy w nazwie
get-show-likely = prawdopodobnie { $source }
get-show-tracker = tracker { $tracker }
get-show-not-known = Jeszcze nieznane
get-show-bytes-of = { $done } z { $size }
get-show-speed-down = ↓ { $speed }/s
get-show-time-left = Zostało { $wait }
get-show-stopping = Zatrzymywanie
get-show-starting = Uruchamianie
get-show-stop = Zatrzymaj
get-show-start-tip = Wznów pobieranie
get-show-stop-tip = Zatrzymaj pobieranie; pobrane dane zostają
get-show-cancelling = Anulowanie
get-show-cancel-tip = Anuluj to pobieranie i przenieś to, co zapisało, do kosza
get-show-cancel-tip-remote = Anuluj to pobieranie i usuń to, co zapisało, na stałe na komputerze, na którym działa { $client }
get-show-episode-order = Pobieraj w kolejności odcinków
get-show-episode-order-on = Włączone: części pobierają się od początku każdego pliku, więc pierwsze odcinki kończą się najpierw.
get-show-cube-skipped = Odcinek { $number }: pominięty
get-show-cube-done = Odcinek { $number }: gotowy
get-show-cube-percent = Odcinek { $number }: { $percent }%
get-show-fact-torrent = Torrent
get-show-fact-release = Wydanie
get-show-fact-from = Z
get-show-fact-saving-to = Zapis do
get-show-span-counting = Liczenie
get-show-span-unknown = { $runs }?
get-show-span-episodes = Odcinki { $runs }
get-show-cube-no-release = Odcinek { $number }: brak wydania od { $group }
get-show-seeders = Seederzy: { $count }
get-show-cube-on-disk = już na dysku, kliknij, aby zastąpić
get-show-cube-downloading = właśnie się pobiera, kliknij, aby zastąpić
get-show-extra-complete-series = Cały serial
get-show-extra-multi-season = Wiele sezonów
get-show-extra-ova = OVA
get-show-extra-ovas = OVA
get-show-extra-specials = Specjale
get-show-extra-movie = Film
get-show-extra-movies = Filmy
get-show-extra-extras = Dodatki
get-show-extra-ep = Odc. { $runs }
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +więcej
get-show-other-zero = { $title } 0
get-show-span-note-plus = + { $items }
get-show-extra-count =
    { $count ->
        [one] + { $count } dodatek
        [few] + { $count } dodatki
        [many] + { $count } dodatków
       *[other] + { $count } dodatku
    }
get-show-extra-videos =
    { $count ->
        [one] { $count } wideo
        [few] { $count } wideo
        [many] { $count } wideo
       *[other] { $count } wideo
    }
get-show-extra-episodes-more = { $episodes } + więcej
get-show-batch-counting-short = liczenie…
get-show-plan-also = Również w tym torrencie
get-show-plan-different-show = Inny serial
get-show-plan-whole-torrent = cały torrent
get-show-plan-videos-unit =
    { $count ->
        [one] wideo
        [few] wideo
        [many] wideo
       *[other] wideo
    }
get-show-plan-other-summary = Ten torrent dotyczy { $other }, a nie { $show }.
get-show-plan-other-fallback = ten serial
get-show-plan-complete-with = Cały serial z: { $items }.
get-show-plan-complete-only = Paczka z całym serialem.
get-show-plan-includes = Zawiera: { $items }.
get-show-plan-items = { $items }.
get-show-plan-extra-beyond =
    { $count ->
        [one] { $count } dodatkowe wideo poza tymi odcinkami.
        [few] { $count } dodatkowe wideo poza tymi odcinkami.
        [many] { $count } dodatkowych wideo poza tymi odcinkami.
       *[other] { $count } dodatkowego wideo poza tymi odcinkami.
    }
get-show-go-other = Pobierz { $title }
get-show-go-other-batch = Pobierz paczkę { $title }
get-show-go-more-count = { $base } + jeszcze { $count }
get-show-go-more = { $base } + więcej

## TorrentRow

torrent-row-state-downloading = Pobieranie
torrent-row-state-stalled = Utknęło
torrent-row-state-metadata = Pobieranie metadanych
torrent-row-state-queued = W kolejce
torrent-row-state-stopped = Zatrzymane
torrent-row-state-done = Gotowe
torrent-row-state-seeding = Wysyłanie
torrent-row-state-checking = Sprawdzanie
torrent-row-state-moving = Przenoszenie
torrent-row-state-error = Błąd
torrent-row-state-files-missing = Brak plików
torrent-row-state-making-room = Robienie miejsca
torrent-row-state-finding-peers = Szukam peerów
torrent-row-state-waiting = Czeka
torrent-row-done-of-size = { $done } z { $size }
torrent-row-speed-down = ↓ { $speed }/s
torrent-row-speed-up = ↑ { $speed }/s
torrent-row-time-left = Zostało { $time }
torrent-row-seeders =
    { $count ->
        [one] { $count } seeder
        [few] { $count } seederzy
        [many] { $count } seederów
       *[other] { $count } seedera
    }
torrent-row-rolling = stopniowo, odcinki { $next }-{ $through } z { $total }
torrent-row-stop = Zatrzymaj
torrent-row-seed = Wysyłaj

## SourceRow

source-row-counts = Seriale: { $count }
source-row-counts-movies =
    { $movies ->
        [one] Seriale: { $count }, { $movies } folder z filmami
        [few] Seriale: { $count }, { $movies } foldery z filmami
        [many] Seriale: { $count }, { $movies } folderów z filmami
       *[other] Seriale: { $count }, { $movies } folderu z filmami
    }
source-row-unavailable = Niedostępny
    .tip = Anibeam nie ma dostępu do tego folderu. Jeśli jest na dysku, który nie jest podłączony lub zamontowany, podłącz go, a Anibeam znów go odczyta. Jeśli folder został przeniesiony, usuń go tutaj i dodaj nowe miejsce.
source-row-rescan = Przeskanuj
source-row-remove-question = Usunąć { $name }, seriale ({ $count }) i ich historię?

## StartSourceSheet

start-source-title = Uruchomić { $service } dla { $name }?
start-source-busy = Uruchamianie { $service }. { $name } włączy się, gdy odpowie; może to potrwać do minuty.
start-source-body = { $service } to usługa, która przeszukuje { $name } dla Anibeam. Uruchomienie włącza ją w tle na tym komputerze i działa dalej po zamknięciu Anibeam.
start-source-starting = Uruchamianie

## SearchProgress

search-progress-why-slow = { $endpoint } odpowiada teraz wolno.
search-progress-searching = Szukanie
search-progress-seconds = { $seconds } s
search-progress-try = Spróbuj { $endpoint }

## ReleaseTable

release-table-col-release = Wydanie
release-table-col-group = Grupa
release-table-col-res = Rozdz.
release-table-col-rip = Rip
release-table-col-ep = Odc.
release-table-col-size = Rozmiar
release-table-col-seeders = Seedy
release-table-col-leechers = Leechy
release-table-col-downloads = Pobrania
release-table-col-released = Wydano
release-table-tick-all = Zaznacz wszystkie wydania
release-table-untick-all = Odznacz wszystkie wydania
release-table-on-disk = Na dysku
release-table-other-on-disk = Inne wydanie na dysku
release-table-season-batch = Paczka sezonu { $season }
release-table-batch = Paczka
release-table-via = przez { $source }
release-table-season-episode = S{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = d MMMM yyyy, HH:mm
release-table-download = Pobierz
release-table-more = i jeszcze { $count }. Zawęź listę lub ją posortuj, aby zobaczyć inne najpierw.
release-table-pick = Wybierz to wydanie

## DownloadsPage

downloads-title = Pobrane
downloads-builtin-client = Wbudowany klient
downloads-start-done = { $name } działa i jest włączony
downloads-disk-film = Film
downloads-disk-watched = Obejrzane: { $size }
downloads-disk-all-watched = wszystko obejrzane
downloads-delete-watched-menu =
    { $count ->
        [one] Każdy obejrzany odcinek: { $count } odcinek, { $size }
        [few] Każdy obejrzany odcinek: { $count } odcinki, { $size }
        [many] Każdy obejrzany odcinek: { $count } odcinków, { $size }
       *[other] Każdy obejrzany odcinek: { $count } odcinka, { $size }
    }
downloads-delete-finished-menu =
    { $count ->
        [one] Każdy zakończony i obejrzany serial: { $count } serial, { $size }
        [few] Każdy zakończony i obejrzany serial: { $count } seriale, { $size }
        [many] Każdy zakończony i obejrzany serial: { $count } seriali, { $size }
       *[other] Każdy zakończony i obejrzany serial: { $count } serialu, { $size }
    }
downloads-titles-and = { $list } i { $last }
downloads-titles-more = { $list } i jeszcze { $count }
downloads-delete-finished-none = Żaden zakończony serial nie jest obejrzany do końca
downloads-delete-watched-none = Na dysku nie ma nic obejrzanego
downloads-delete-finished-heading =
    { $count ->
        [one] Usunąć { $count } zakończony serial, { $size }?
        [few] Usunąć { $count } zakończone seriale, { $size }?
        [many] Usunąć { $count } zakończonych seriali, { $size }?
       *[other] Usunąć { $count } zakończonego serialu, { $size }?
    }
downloads-delete-finished-base = { $titles }. Obejmuje tylko seriale oznaczone jako zakończone, z każdym odcinkiem obejrzanym; seriale wciąż emitowane lub niepotwierdzone zostają. Wszystkie ich pliki (także dodatki) zostaną przeniesione do kosza, a ich torrenty usunięte z { $client }, więc można je pobrać ponownie.
downloads-delete-watched-heading =
    { $count ->
        [one] Usunąć { $count } obejrzany odcinek, { $size }?
        [few] Usunąć { $count } obejrzane odcinki, { $size }?
        [many] Usunąć { $count } obejrzanych odcinków, { $size }?
       *[other] Usunąć { $count } obejrzanego odcinka, { $size }?
    }
downloads-delete-watched-base = Każdy obejrzany odcinek we wszystkich serialach. Nieobejrzane odcinki i dodatki zostają. Pliki i napisy zostaną przeniesione do kosza, więc możesz je odzyskać. Ich torrenty zostaną usunięte z { $client }, więc można je pobrać ponownie.
downloads-move-to-trash = Przenieś do kosza
downloads-remove-group-torrents =
    { $count ->
        [one] Usuń torrent
        [few] Usuń jego { $count } torrenty
        [many] Usuń jego { $count } torrentów
       *[other] Usuń jego { $count } torrenta
    }
downloads-run-span = { $from }-{ $to }
downloads-run-pair = { $first } i { $second }
downloads-gap-missing =
    { $count ->
        [one] Brak odcinka { $runs }
        [few] Brak odcinków { $runs }
        [many] Brak odcinków { $runs }
       *[other] Brak odcinków { $runs }
    }
downloads-gap-not-downloaded =
    { $count ->
        [one] Nie pobrano odcinka { $runs }
        [few] Nie pobrano odcinków { $runs }
        [many] Nie pobrano odcinków { $runs }
       *[other] Nie pobrano odcinków { $runs }
    }
downloads-gap-then-not-downloaded = nie pobrano { $runs }
downloads-trying-query = Próba: { $query }
downloads-client-settings = Ustawienia klienta torrentów
downloads-error-unknown = Coś poszło nie tak. Spróbuj ponownie.
downloads-search-all-off = Wszystkie źródła są wyłączone. Włącz jedno, aby szukać.
downloads-turn-on = Włącz { $name }
downloads-search-no-sources = Nie ma jeszcze źródeł wyszukiwania. Dodaj listę źródeł w Ustawieniach, w sekcji Pobieranie.
downloads-no-sources = Nie ma jeszcze źródeł do przeszukania
downloads-search-none-started = Żadne źródło nie mogło rozpocząć wyszukiwania. Spróbuj za chwilę.
downloads-auto-resolution = Zawężono do { $resolution }, najwyższej dostępnej
downloads-search-one-failed = Wyszukiwanie w { $name } nie zadziałało. Spróbuj ponownie albo przeszukaj inne źródło.
downloads-search-all-failed = Żadne źródło nie mogło wyszukać. Spróbuj za chwilę.
downloads-narrowing-on = Zawężanie w { $name }
downloads-refine-zero = Nic by nie zostało, więc lista zostaje bez zmian.
downloads-refine-no-match = Żadne wydanie nie pasuje do tego słowa.
downloads-refine-empty = Wpisz słowo do zawężenia.
downloads-refine-no-change = To nic nie zmieni.
downloads-movie-tick-one = Zaznacz jedno wydanie, potem kliknij Pobierz jako film.
downloads-group-downloading = Pobieranie
downloads-group-seeding = Wysyłanie
downloads-group-done = Gotowe
downloads-group-stopped = Zatrzymane
downloads-group-broken = Brak plików
downloads-sub-nofeed = Nie można obserwować
downloads-sub-complete = Kompletne
downloads-sub-airing = W emisji
downloads-sub-incomplete = Niekompletne
downloads-sub-missing = Nie ma w bibliotece
downloads-torrents =
    { $count ->
        [one] { $count } torrent
        [few] { $count } torrenty
        [many] { $count } torrentów
       *[other] { $count } torrenta
    }
downloads-rule-film-on-disk = Film, na dysku
downloads-rule-all-here = Wszystkie tutaj: { $total }
downloads-rule-next =
    { $predicted ->
        [yes] Odc. { $episode } przewidywany za { $time }
       *[no] Odc. { $episode } za { $time }
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] Odc. { $episode }-{ $through } przewidywane za { $time }
       *[no] Odc. { $episode }-{ $through } za { $time }
    }
downloads-rule-have-of = Tutaj { $have } z { $total }
downloads-rule-have =
    { $count ->
        [one] Tutaj { $count } odcinek
        [few] Tutaj { $count } odcinki
        [many] Tutaj { $count } odcinków
       *[other] Tutaj { $count } odcinka
    }
downloads-tag-not-downloaded = Nie pobrano
downloads-tag-missing = Brakuje: { $count }
downloads-tag-n-not-downloaded = Nie pobrano: { $count }
downloads-tag-unknown = Nieznane
downloads-speed-down = ↓ { $speed }/s
downloads-time-left = Zostało { $time }
downloads-repair-trying = Próba krótszych wyszukiwań
downloads-sent-to-client = Wysłano { $title } do { $client }
# $client is another computer that took it and has not said it is in yet.
downloads-sent-to-client-adding = Wysłano { $title } do { $client }. Nadal trwa dodawanie.
downloads-send-said = { $title }: { $text }
downloads-files-torrents = to, co pobrały torrenty
downloads-files-folder-and = { $folder } i { $torrents }
downloads-unsubscribe-heading = Anulować subskrypcję { $title }?
downloads-followed-times = Obserwowane { $count } razy
downloads-keep-one = Zachowaj jedną
downloads-keep-heading = Zachowaj jedną subskrypcję dla { $title }
downloads-keep-confirm =
    { $count ->
        [one] Usuń pozostałą
        [few] Usuń pozostałe { $count }
        [many] Usuń pozostałe { $count }
       *[other] Usuń pozostałe { $count }
    }
downloads-unsubscribe-base = Jej kanał i reguła pobierania zostaną usunięte z { $client }, więc nowe odcinki nie będą się pobierać.
downloads-unsubscribe-complete-heading = Anulować subskrypcje wszystkich kompletnych seriali ({ $count })?
downloads-unsubscribe-complete-base = Ich kanały i reguły pobierania zostaną usunięte z { $client }. Wszystkie ich odcinki są już w Twojej bibliotece.
downloads-files-folders-and-torrents = ich foldery i to, co pobrały ich torrenty
downloads-files-their-folders = ich foldery
downloads-subscription-stays = { $base } Subskrypcja zostaje.
downloads-cancel-heading = Anulować { $title }?
downloads-cancel-group-base =
    { $count ->
        [one] Jego pobieranie zostanie zatrzymane i usunięte z { $client }.
        [few] Jego pobrania ({ $count }) zostaną zatrzymane i usunięte z { $client }.
        [many] Jego pobrania ({ $count }) zostaną zatrzymane i usunięte z { $client }.
       *[other] Jego pobrania ({ $count }) zostaną zatrzymane i usunięte z { $client }.
    }
downloads-files-so-far-it = to, co dotąd pobrało
downloads-files-so-far-they = to, co dotąd pobrały
downloads-cancel-download = Anuluj pobieranie
downloads-keep-downloading = Pobieraj dalej
downloads-remove-heading = Usunąć { $title }?
downloads-remove-group-base =
    { $count ->
        [one] Jego torrent zostanie usunięty z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
        [few] Jego torrenty ({ $count }) zostaną usunięte z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
        [many] Jego torrenty ({ $count }) zostaną usunięte z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
       *[other] Jego torrenty ({ $count }) zostaną usunięte z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
    }
downloads-remove-detail-base =
    { $count ->
        [one] Jego { $count } torrent zostanie usunięty z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
        [few] Jego torrenty ({ $count }) zostaną usunięte z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
        [many] Jego torrenty ({ $count }) zostaną usunięte z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
       *[other] Jego torrenty ({ $count }) zostaną usunięte z { $client }; pliki zostają, chyba że zaznaczysz pole poniżej.
    }
downloads-remove-missing-heading =
    { $count ->
        [one] Usunąć { $count } torrent z brakującymi plikami?
        [few] Usunąć { $count } torrenty z brakującymi plikami?
        [many] Usunąć { $count } torrentów z brakującymi plikami?
       *[other] Usunąć { $count } torrenta z brakującymi plikami?
    }
downloads-remove-missing-base =
    { $count ->
        [one] Zostanie usunięty z { $client }. Żaden plik nie zostanie ruszony, a pozostałe torrenty i subskrypcje zostają.
        [few] Zostaną usunięte z { $client }. Żaden plik nie zostanie ruszony, a pozostałe torrenty i subskrypcje zostają.
        [many] Zostaną usunięte z { $client }. Żaden plik nie zostanie ruszony, a pozostałe torrenty i subskrypcje zostają.
       *[other] Zostaną usunięte z { $client }. Żaden plik nie zostanie ruszony, a pozostałe torrenty i subskrypcje zostają.
    }
downloads-remove-torrent-heading = Usunąć ten torrent?
downloads-files-it-downloaded = to, co pobrał
downloads-cancel-torrent-heading = Anulować to pobieranie?
downloads-cancel-many-heading =
    { $count ->
        [one] Anulować { $count } pobranie?
        [few] Anulować { $count } pobrania?
        [many] Anulować { $count } pobrań?
       *[other] Anulować { $count } pobrania?
    }
downloads-cancel-many-base = Wszystkie pobrania tego serialu zostaną zatrzymane i usunięte z { $client }.
downloads-cancel-many-finished = { $base } Ukończone ({ $count }) też zostaną usunięte z { $client }, a ich pliki zostają.
downloads-cancel-all = Anuluj wszystkie
downloads-summary-connecting = Łączenie.
downloads-summary-client-on = { $client } { $version } jest połączony.
downloads-summary-client-off = { $client } nie jest połączony. Sprawdź jego adres i hasło w Ustawieniach, w sekcji Pobieranie.
downloads-summary-native = Anibeam sam przeszukuje Twoje źródła.
downloads-summary-native-with = Anibeam sam przeszukuje Twoje źródła. { $client }
downloads-subscribed-as = Zasubskrybowano jako { $name }.
# $client is another computer that was asked and has not said it follows the show yet.
downloads-asked-to-subscribe = Poproszono { $client } o subskrypcję { $name }. Nadal trwa konfiguracja.
downloads-repaired =
    { $count ->
        [one] Naprawiono { $name }: kanał znajduje { $count } wydanie
        [few] Naprawiono { $name }: kanał znajduje { $count } wydania
        [many] Naprawiono { $name }: kanał znajduje { $count } wydań
       *[other] Naprawiono { $name }: kanał znajduje { $count } wydania
    }
downloads-repaired-keeps =
    { $count ->
        [one] Naprawiono { $name }: kanał znajduje { $count } wydanie, a reguła zachowuje „{ $term }”
        [few] Naprawiono { $name }: kanał znajduje { $count } wydania, a reguła zachowuje „{ $term }”
        [many] Naprawiono { $name }: kanał znajduje { $count } wydań, a reguła zachowuje „{ $term }”
       *[other] Naprawiono { $name }: kanał znajduje { $count } wydania, a reguła zachowuje „{ $term }”
    }
downloads-sent-torrents =
    { $count ->
        [one] Wysłano { $count } torrent do { $client }.
        [few] Wysłano { $count } torrenty do { $client }.
        [many] Wysłano { $count } torrentów do { $client }.
       *[other] Wysłano { $count } torrenta do { $client }.
    }
downloads-sent-torrents-adding =
    { $count ->
        [one] Wysłano { $count } torrent do { $client }. Nadal jest dodawany.
        [few] Wysłano { $count } torrenty do { $client }. Nadal są dodawane.
        [many] Wysłano { $count } torrentów do { $client }. Nadal są dodawane.
       *[other] Wysłano { $count } torrenta do { $client }. Nadal są dodawane.
    }
downloads-added-torrents =
    { $count ->
        [one] Dodano { $count } torrent.
        [few] Dodano { $count } torrenty.
        [many] Dodano { $count } torrentów.
       *[other] Dodano { $count } torrenta.
    }
downloads-trashed-paths =
    { $count ->
        [one] { $title }: { $count } ścieżkę przeniesiono do kosza
        [few] { $title }: { $count } ścieżki przeniesiono do kosza
        [many] { $title }: { $count } ścieżek przeniesiono do kosza
       *[other] { $title }: { $count } ścieżki przeniesiono do kosza
    }
downloads-show-gone = Tego serialu nie ma już w bibliotece
downloads-activity-hide = Ukryj aktywność
downloads-activity = Aktywność
downloads-moving =
    { $count ->
        [one] { $count } aktywne pobieranie
        [few] { $count } aktywne pobrania
        [many] { $count } aktywnych pobrań
       *[other] { $count } aktywnego pobrania
    }
downloads-back = Wróć do Pobranych
downloads-chip-search-ready = Wyszukiwanie gotowe
downloads-chip-search-starting = Wyszukiwanie startuje
downloads-chip-search-off = Wyszukiwanie wył.
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } wył.
downloads-chip-client-not-connected = { $client } nie jest połączony. Połącz ponownie albo sprawdź jego adres w Ustawieniach
downloads-chip-client-switch = Kliknij, aby zmienić klienta
downloads-connecting = Łączenie
downloads-reconnect = Połącz ponownie
downloads-search-placeholder = Szukaj serialu lub nazwy wydania
downloads-search-go-tip = Szukaj nazw wydań w { $names }
downloads-search-go-off = Wszystkie źródła są wyłączone.
downloads-suggest-airing =
    { $predicted ->
        [yes] W emisji, odcinek { $episode } przewidywany za { $time }
       *[no] W emisji, odcinek { $episode } za { $time }
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] W emisji, odcinki { $episode }-{ $through } przewidywane za { $time }
       *[no] W emisji, odcinki { $episode }-{ $through } za { $time }
    }
downloads-suggest-finished = Zakończony
downloads-suggest-in-library = W Twojej bibliotece
downloads-suggest-on-anilist = Na AniList, nie w Twojej bibliotece
downloads-plan-to-watch = Planuję obejrzeć
downloads-suggest-release-search = Zamiast tego szukaj nazw wydań „{ $query }” w { $names }
downloads-key-return = Enter
downloads-magnet-invalid = Ten link magnet nie wskazuje żadnego torrenta
downloads-magnet-film = Pobierz jako film
downloads-sources = Źródła
downloads-source-hint-starting = uruchamianie
downloads-source-hint-down = nie działa
downloads-source-with-state = { $name }: { $state }
downloads-source-tip-down = { $name } potrzebuje usługi pomocniczej, która nie działa. Kliknij, aby ją uruchomić.
downloads-source-tip-on = Wyszukiwania pytają { $name }. Kliknij, aby wyłączyć.
downloads-source-tip-off = Wyłączone. Kliknij, aby znów pytać { $name }.
downloads-source-tip-url = { $tip } { $url }
downloads-check = Sprawdź
    .tip = Pyta, czy każde źródło uruchamiane na żądanie działa. Niczego nie uruchamia.
downloads-check-busy = Sprawdzanie
downloads-back-to-grid = Wróć do siatki
    .tip = Wróć do { $title } i tego, co znalazł każdy dostawca. Escape robi to samo.
downloads-releases-on =
    { $count ->
        [one] { $count } wydanie w { $name }
        [few] { $count } wydania w { $name }
        [many] { $count } wydań w { $name }
       *[other] { $count } wydania w { $name }
    }
downloads-found-searching = szukanie
downloads-found-failed = błąd
downloads-found-cancelled = anulowano
downloads-found-retry-tip =
    { $why }
    Kliknij, aby spróbować ponownie
downloads-facet-groups = Grupa
downloads-facet-quality = Jakość
downloads-facet-words = Słowa
downloads-filters-fewer = Mniej filtrów
downloads-filters-more = Więcej filtrów ({ $count })
downloads-narrow-placeholder = Zawęź słowem albo -słowo, aby pominąć
downloads-best-match = Najlepsze
    .tip = Zostawia wydania podobne do najlepszego: { $query }
downloads-best-match-none = Żadne wydanie się tu nie wyróżnia
downloads-strip-have-of = { $have } z { $total } odcinków na dysku
downloads-strip-have =
    { $count ->
        [one] { $count } odcinek na dysku
        [few] { $count } odcinki na dysku
        [many] { $count } odcinków na dysku
       *[other] { $count } odcinka na dysku
    }
downloads-strip-next =
    { $predicted ->
        [yes] odcinek { $episode } przewidywany za { $time }
       *[no] odcinek { $episode } za { $time }
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] odcinki { $episode }-{ $through } przewidywane za { $time }
       *[no] odcinki { $episode }-{ $through } za { $time }
    }
downloads-strip-complete = kompletne
downloads-strip-line-more = { $disk }, { $more }.
downloads-sentence = { $text }.
downloads-strip-none-on-disk = Żadne z tych wydań nie dotyczy odcinka, który już masz.
downloads-strip-on-disk =
    { $count ->
        [one] { $count } wydanie tutaj to plik, który masz, oznaczony Na dysku
        [few] { $count } wydania tutaj to pliki, które masz, oznaczone Na dysku
        [many] { $count } wydań tutaj to pliki, które masz, oznaczone Na dysku
       *[other] { $count } wydania tutaj to pliki, które masz, oznaczone Na dysku
    }
downloads-strip-other-on-disk =
    { $count ->
        [one] { $count } wydanie dotyczy odcinka, który masz z innego wydania
        [few] { $count } wydania dotyczą odcinka, który masz z innego wydania
        [many] { $count } wydań dotyczy odcinka, który masz z innego wydania
       *[other] { $count } wydania dotyczy odcinka, który masz z innego wydania
    }
downloads-strip-both = { $first }; { $second }.
downloads-tick-missing =
    { $count ->
        [one] Zaznacz { $count } brakujący odcinek
        [few] Zaznacz { $count } brakujące odcinki
        [many] Zaznacz { $count } brakujących odcinków
       *[other] Zaznacz { $count } brakującego odcinka
    }
    .tip = Dla każdego brakującego odcinka zaznacza wydanie z największą liczbą seedów
downloads-open-in-library = Otwórz w bibliotece
downloads-not-this-show = Nie ten serial
downloads-no-releases = Brak wydań
downloads-try-source = Spróbuj { $name }
downloads-ticked =
    { $count ->
        [one] Zaznaczono { $count } wydanie
        [few] Zaznaczono { $count } wydania
        [many] Zaznaczono { $count } wydań
       *[other] Zaznaczono { $count } wydania
    }
downloads-nothing-ticked = Nic nie zaznaczono
downloads-ticked-size = Razem { $size }.
downloads-tick-all = Zaznacz wszystko
downloads-working = Pracuję
downloads-download-ticked =
    { $count ->
        [one] Pobierz { $count } wydanie
        [few] Pobierz { $count } wydania
        [many] Pobierz { $count } wydań
       *[other] Pobierz { $count } wydania
    }
downloads-download-shown = Pobierz widoczne ({ $count })
downloads-download-all = Pobierz wszystkie ({ $count })
downloads-download-movie = Pobierz jako film
    .tip = Jedno zaznaczone wydanie, zapisane prosto do folderu z filmami
downloads-subscribe = Subskrybuj
downloads-name-placeholder = Wzięte z pierwszego wydania
downloads-subscribe-search = Subskrybuj to wyszukiwanie
downloads-subscribe-no-feed = Tu nie ma kanału do subskrypcji
downloads-preview-again = Pokaż regułę ponownie
downloads-preview-show = Pokaż regułę, którą tworzy
downloads-preview-from = Z { $host }
downloads-preview-from-named = Z { $host } ({ $name })
downloads-preview-must = Musi zawierać { $terms }
downloads-preview-must-not = Nie może zawierać { $terms }
downloads-lens-gaps-count = Braki w bibliotece  { $count }
downloads-lens-airing-count = W emisji  { $count }
downloads-lens-following-count = Obserwowane  { $count }
downloads-lens-downloaded-count = Pobrane  { $count }
downloads-nothing-missing = Niczego nie brakuje
downloads-need-files =
    { $count ->
        [one] W { $count } pobraniu brakuje plików
        [few] W { $count } pobraniach brakuje plików
        [many] W { $count } pobraniach brakuje plików
       *[other] W { $count } pobraniach brakuje plików
    }
downloads-need-errors =
    { $count ->
        [one] { $count } pobieranie zatrzymało się z powodu błędu
        [few] { $count } pobierania zatrzymały się z powodu błędu
        [many] { $count } pobierań zatrzymało się z powodu błędu
       *[other] { $count } pobierania zatrzymały się z powodu błędu
    }
downloads-need-show = Pokaż
downloads-lens-airing-none = Nic w bibliotece nie jest w emisji
downloads-airing-now = Teraz w emisji
downloads-lens-following = Obserwowane
downloads-card-next =
    { $predicted ->
        [yes] Odcinek { $episode } przewidywany za { $time }
       *[no] Odcinek { $episode } za { $time }
    }
downloads-card-next-span =
    { $predicted ->
        [yes] Odcinki { $episode }-{ $through } przewidywane za { $time }
       *[no] Odcinki { $episode }-{ $through } za { $time }
    }
downloads-rules-error = Anibeam nie mógł odczytać subskrypcji. Spróbuj za chwilę.
downloads-removing-to-go = Usuwanie, zostało { $count }
downloads-unsubscribe-all = Anuluj wszystkie ({ $count })
downloads-unsubscribe = Anuluj subskrypcję
downloads-no-rules = Brak subskrypcji
downloads-search = Szukaj
downloads-usage-watched = Obejrzane
downloads-usage-not-watched = Nieobejrzane
downloads-deleting = Usuwanie
downloads-delete-watched = Usuń obejrzane
downloads-delete-watched-frees = Usuń obejrzane ({ $size })
downloads-remove-all = Usuń wszystkie ({ $count })
downloads-on-disk = Na dysku
downloads-nothing-downloaded = Nic nie pobrano
downloads-client-off-title = { $client } nie jest połączony
downloads-connect-again = Połącz ponownie
downloads-view-grid = Siatka
downloads-view-list = Lista
downloads-chip-subscribed = Subskrybowane
downloads-speed-up = ↑ { $speed }/s
downloads-broken-some = Z brakującymi plikami: { $count }
downloads-tag-watched = Obejrzane

## PlayerDelays.qml

player-delays-title = Opóźnienie
player-delays-subtitles = Napisy
player-delays-audio = Dźwięk
player-delays-subtitles-earlier = Napisy 0,1 s wcześniej
player-delays-subtitles-later = Napisy 0,1 s później
player-delays-audio-earlier = Dźwięk 0,1 s wcześniej
player-delays-audio-later = Dźwięk 0,1 s później
player-delays-reset = Wyzeruj do następnego pliku
player-delays-none = Bez opóźnienia

## TrackPicker.qml

track-picker-off = Wył.

## RollControls.qml

roll-controls-window = W gotowości { $ahead }: odcinki { $next }-{ $through } z { $total }
roll-controls-window-watched = W gotowości { $ahead }: odcinki { $next }-{ $through } z { $total }, obejrzane: { $watched }
roll-controls-more = Pobierz jeszcze { $count }
roll-controls-more-tip = Pobierz następne odcinki teraz. Pobieranie stopniowe wznowi się, gdy nadrobisz.
roll-controls-fewer-tip = Trzymaj o jeden mniej do przodu
roll-controls-ahead = { $count } do przodu
roll-controls-further-tip = Trzymaj o jeden więcej do przodu
roll-controls-all = Pobierz wszystko
roll-controls-all-tip = Przestań trzymać kilka w gotowości i pobierz każdy pozostały odcinek
roll-controls-all-question = Pobrać wszystkie pozostałe odcinki ({ $count })?

## PlayerChrome.qml

player-chrome-delays = Opóźnienie napisów i dźwięku
player-chrome-audio = Ścieżka dźwiękowa
player-chrome-subtitles = Napisy
player-chrome-subtitles-off = Napisy wył.
player-chrome-casting-to = Przesyłanie na: { $device }
player-chrome-cast = Prześlij na TV
player-chrome-mark-watched = Oznacz jako obejrzane
player-chrome-shortcuts = Skróty klawiszowe
player-chrome-fullscreen = Pełny ekran
player-chrome-exit-fullscreen = Zamknij pełny ekran
player-chrome-stay = Zostań
player-chrome-skip-intro = Pomiń intro
player-chrome-skip-outro = Pomiń outro
player-chrome-playing-on = Odtwarzanie na: { $device }
player-chrome-replay = Powtórz

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = 10 sekund wstecz
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = 10 sekund do przodu
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = Odtwórz tutaj

## PlayerPage.qml

player-title = Odtwarzacz
player-next = Dalej
player-next-season = Następny sezon
player-extra-no-next = Dodatek nie ma następnego odcinka
player-last-episode = To ostatni odcinek
player-extra-no-previous = Dodatek nie ma poprzedniego odcinka
player-first-episode = To pierwszy odcinek
player-resumed-at = Wznowiono od { $time }
player-start-over = Od początku
player-audio-track = Dźwięk: { $track }
player-subtitles-track = Napisy: { $track }
player-subtitles-on = Napisy: wł.
player-subtitles-off = Napisy wył.
player-no-subtitles = Ten plik nie ma napisów
# A delay in seconds, signed: "+0.1 s", "0.0 s"
player-delay-seconds = { $value } s
player-audio-delay = Opóźnienie dźwięku { $value }
player-subtitle-delay = Opóźnienie napisów { $value }
player-volume = Głośność { $volume }
player-speed = Prędkość { $speed }×
player-hold-fast = 2× po przytrzymaniu
player-no-chapters = Ten plik nie ma rozdziałów
player-last-chapter = To ostatni rozdział
player-chapter = Rozdział { $number }
player-chapter-titled = Rozdział { $number }: { $title }
player-screenshot-saved = Zapisano w Obrazy/Anibeam
player-skipped-intro = Pominięto intro
player-skipped-outro = Pominięto outro
player-undo = Cofnij
player-not-tracked-because = Nie zapisano: { $reason }.
# A tracker and what it said: "AniList: the show is hidden"
player-outcome-said = { $tracker }: { $words }
player-outcome-failed = Nie udało się zaktualizować { $tracker }
player-outcome-ok = { $tracker }: OK
player-outcome-at = { $tracker }: { $progress }
player-outcome-tracked = Zapisano
player-outcome-not-tracked = Nie zapisano
player-outcome-could-not-update = Nie udało się zaktualizować listy
# $list is each tracker's outcome joined by "; "
player-outcome-tracked-list = Zapisano: { $list }
player-outcome-not-tracked-list = Nie zapisano: { $list }
player-outcome-failed-list = Nie udało się zaktualizować listy: { $list }
player-rated = Oceniono na { $score }
player-score-failed = Nie udało się zapisać oceny
player-would-not-play = Tego odcinka nie udało się odtworzyć. Plik może być uszkodzony albo zniknął.
player-get-it-again = Pobierz ponownie
player-frame = Klatka { $number } w { $time }
player-audio-title = Dźwięk
player-subtitles-title = Napisy
player-cast-to = Prześlij na
player-cast-looking = Szukanie Chromecastów i telewizorów
player-cast-unreachable = Brak połączenia z telewizorem
player-cast-tv = TV
player-cast-stop = Zatrzymaj przesyłanie na: { $device }
player-cast-connecting = Łączenie
player-cast-loading = Wczytywanie
player-cast-playing = Odtwarzanie
player-cast-paused = Wstrzymano
player-cast-finished = Zakończono
player-cast-stopped = Zatrzymano
player-cast-device = { $device }, { $kind }
player-rate-prompt = Zapisano ostatni odcinek. Ocenić ten serial?
player-rate = Oceń
player-not-now = Nie teraz
player-rewatching = Oglądasz ponownie?

## EndpointReposPanel.qml

endpoint-repos-panel-title = Listy źródeł
endpoint-repos-panel-could-not-start = Anibeam nie mógł tego uruchomić. Spróbuj za chwilę.
endpoint-repos-panel-needs-value = { $name } potrzebuje wartości
endpoint-repos-panel-values-of = Wartości { $name }
endpoint-repos-panel-asks-again = { $name } w wersji { $version } pyta ponownie
# $fields is the field names joined by ", "
endpoint-repos-panel-needs-fields = Przed wyszukiwaniem potrzebuje pól: { $fields }.
endpoint-repos-panel-no-longer-offered = Jego lista źródeł już go nie oferuje.
endpoint-repos-panel-update-requests-to = Aktualizacja wysyła zapytania do { $host }.
endpoint-repos-panel-unreadable = Nie udało się odczytać tej listy źródeł. Kliknij Odśwież listy, aby spróbować ponownie.
endpoint-repos-panel-checking = Sprawdzanie
endpoint-repos-panel-add = Dodaj
endpoint-repos-panel-fingerprint = Odcisk klucza  { $fingerprint }
endpoint-repos-panel-saving = Zapisywanie
endpoint-repos-panel-install = Zainstaluj
endpoint-repos-panel-update = Aktualizuj
endpoint-repos-panel-added-by-you = dodane przez Ciebie
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = Aktualizuj do v{ $version }
endpoint-repos-panel-add-value = Dodaj wartość
endpoint-repos-panel-change = Zmień { $fields }
endpoint-repos-panel-asks-for = Prosi o pola: { $fields }.
endpoint-repos-panel-by-hand = Dodaj ręcznie
endpoint-repos-panel-name = Nazwa
endpoint-repos-panel-refreshing = Odświeżanie
endpoint-repos-panel-refresh = Odśwież listy
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = Dodać tę listę źródeł z linku?
endpoint-repos-panel-link-no-url = Ten link nie zawiera adresu listy źródeł.
endpoint-repos-panel-link-not-a-url = Nie udało się odczytać adresu listy źródeł z tego linku.
endpoint-repos-panel-link-not-https = Adres listy źródeł w tym linku nie używa https, więc nic nie dodano.
endpoint-repos-panel-adult-name = { $name } (18+)

## SourceAttach.qml

source-attach-placeholder = Wklej adres listy źródeł
source-attach-what = Czym jest lista źródeł?
source-attach-recent = Używane wcześniej
source-attach-added = { $count ->
    [one] Dodano { $name }: włączone źródła: { $count }.
   *[other] Dodano { $name }: włączone źródła: { $count }.
}
source-attach-added-none = Dodano { $name }. Brak nowych źródeł do włączenia.
source-attach-waiting = { $count ->
    [one] { $names } najpierw potrzebuje wartości.
   *[other] { $names } najpierw potrzebują wartości.
}
source-attach-fill-in = Uzupełnij

## ScheduleSheet.qml

schedule-episodes-range = Odcinki { $first }-{ $last }
# Qt date formats: a full day, a month, and the short ones on an episode tile
schedule-day-format = ddd d MMM yyyy
schedule-month-format = MMMM yyyy
schedule-tile-day-format = d MMM
schedule-tile-month-format = MMM yyyy
schedule-some-time-in = Kiedyś w { $year }
schedule-no-date-yet = Jeszcze bez daty
# A date guessed from a weekly run
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = Bez daty
schedule-tile-last = Ostatni
schedule-tile-out = Wyszedł
schedule-ends-at = Kończy się na odcinku { $number }
schedule-dated-by-site = Daty z { $site }: { $count }
schedule-dated-by-record = Z metadanych: { $count }
schedule-set-by-you = Ustawione przez Ciebie: { $count }
schedule-guessed-weekly = Zgadnięte co tydzień: { $count }
schedule-nothing-set = Jeszcze nic nie ustawiono
schedule-saved = Zapisano
schedule-cleared = Wyczyszczono notatki harmonogramu
schedule-title = Odcinki i daty
schedule-season = Sezon { $number }
schedule-ask-agent = Zapytaj { $agent }
schedule-done-pasting = Gotowe
schedule-paste-list = Wklej listę
schedule-agent-looking = { $agent } szuka dat. Nic nie zostanie zapisane, dopóki nie klikniesz Zapisz.
schedule-agent-stopped = { $agent } się zatrzymał: { $error }
schedule-stop = Zatrzymaj
schedule-paste-placeholder = Wklej listę wydań, tabelę albo post
schedule-show-more = Pokaż więcej odcinków
schedule-picked-one = Odcinek { $number }:
schedule-picked = { $count ->
    [one] { $count } odcinek:
    [few] { $count } odcinki:
    [many] { $count } odcinków:
   *[other] { $count } odcinka:
}
# What a typed date may look like; the parser reads these shapes
schedule-date-placeholder = 7 stycznia, marzec 2027, 2027
schedule-set-date = Ustaw datę
schedule-weekly = Co tydzień
schedule-not-last = Nie ostatni
schedule-last-episode = Ostatni odcinek
schedule-clear-date = Wyczyść datę

## ShowPage.qml

show-title = Serial
# AniList's formats
# AniList's airing states
# $runtime is a length such as "24 min"
show-runtime-each = po { $runtime }
show-add-to-list = Dodaj do listy
show-moving-to = Przenoszenie do: { $list }
show-moved-to = Przeniesiono do: { $list }
show-relation-related = Powiązane
show-relation-format = { $relation }, { $format }
show-no-poster = Brak plakatu
show-reading-anilist = Czytanie AniList
show-not-in-library = Nie ma w Twojej bibliotece
show-get-episodes = Pobierz odcinki
show-trailer = Zwiastun
show-forecast = { $percent }% dla Ciebie
show-because-you-watched = Bo oglądałeś
show-hidden-loved = { $count ->
    [one] Pasuje do ukrytego tagu, który zwykle lubisz
    [few] Pasuje do { $count } ukrytych tagów, które zwykle lubisz
    [many] Pasuje do { $count } ukrytych tagów, które zwykle lubisz
   *[other] Pasuje do { $count } ukrytych tagów, które zwykle lubisz
}
show-you-gave-it = Oceniłeś na { $score }
show-story = Fabuła
show-related = Powiązane
show-recommendations = Polecane
show-from-anilist = Z AniList
show-reading-rest = Czytanie reszty z AniList

## ConnectSheet.qml

# $name is the tracker: AniList or MyAnimeList
connect-connected-to = Połączono z { $name }
connect-connect-to = Połącz { $name }
connect-did-not-finish = Logowanie się nie zakończyło
connect-finish-in-browser = Dokończ w przeglądarce
# $account is the user's name on the tracker
connect-signed-in-anilist = Zalogowano jako { $account }. Twoja lista jest na stronie Oglądam.
connect-signed-in-mal = Zalogowano jako { $account }. Odcinki są tam oznaczane, gdy oglądasz.
connect-page-open = Strona logowania { $name } jest otwarta w przeglądarce. Zatwierdź tam Anibeam, a to okno zamknie się automatycznie.
connect-page-opening = Otwieranie strony logowania { $name } w przeglądarce.
connect-open-watching = Otwórz Oglądam
connect-done = Gotowe
connect-open-again = Otwórz ponownie stronę logowania
connect-client-secret = Client secret
connect-save-try-again = Zapisz i spróbuj ponownie
connect-change-client-id = Zmień Client ID
connect-step-create-anilist = Utwórz klienta w AniList
connect-step-create-mal = Utwórz aplikację w MyAnimeList
connect-step-create-anilist-body = Otwórz ustawienia deweloperskie AniList, utwórz nowego klienta i wklej ten adres w pole Redirect URL dokładnie tak, jak jest tutaj.
connect-step-create-mal-body = Otwórz stronę API MyAnimeList, utwórz ID z App Type "other" i wklej ten adres w pole App Redirect URL dokładnie tak, jak jest tutaj.
connect-open-developer-page = Otwórz stronę dla deweloperów
connect-copy-address = Kopiuj adres
connect-step-paste-id = Wklej ID aplikacji
connect-step-paste-id-anilist = AniList nazywa to Client ID: numer na stronie Twojego nowego klienta.
connect-step-paste-id-mal = MyAnimeList nazywa to Client ID: długi ciąg na stronie Twojej nowej aplikacji.
connect-client-id = Client ID
connect-client-secret-web = Client secret (tylko dla aplikacji Web)
connect-step-connect-body = Otworzy się przeglądarka, w której zalogujesz się do { $name } i zatwierdzisz Anibeam.

## SettingsPage

settings-title = Ustawienia
settings-search-placeholder = Szukaj ustawień
settings-needs-attention = Wymaga uwagi
settings-section-library = Biblioteka
settings-section-player = Odtwarzacz
settings-section-accounts = Konta
settings-section-appearance = Wygląd
settings-section-playback = Odtwarzanie
settings-section-keys = Klawiatura
settings-section-downloads = Pobieranie
settings-section-tracking = Śledzenie
settings-section-connections = Połączenia
settings-section-plugins = Wtyczki
settings-section-browse = Przeglądanie
settings-section-storage = Dane i pamięć
settings-section-security = Bezpieczeństwo i prywatność
settings-section-advanced = Zaawansowane
settings-section-about = Informacje
settings-section-supporters = Wspierający
settings-section-developer = Deweloper
settings-results =
    { $count ->
        [one] Pasuje { $count } ustawienie
        [few] Pasują { $count } ustawienia
        [many] Pasuje { $count } ustawień
       *[other] Pasuje { $count } ustawienia
    }
settings-results-none = Nic nie pasuje

# The search's index: each row or group by its name, as its own tab shows it, and the
# words a person might type for it
settings-find-folders =
    .words = dodaj folder skanuj przeskanuj usuń źródło ścieżka kolekcja
settings-find-matching =
    .words = metadane informacje o serialu dostawca anilist tvmaze kolejność dopasowanie
settings-find-hidden-shows =
    .words = ukryte pokaż
settings-find-hidden-airing =
    .words = nie interesuje emisja pokaż ponownie
settings-find-calendar =
    .words = kalendarz ics ical emisja harmonogram subskrybuj
settings-find-anime-lists =
    .words = anilist myanimelist mal zaloguj połącz logowanie konto rozłącz serwis
settings-find-main-list =
    .words = postęp karty główny serwis
settings-find-sync-now =
    .words = odśwież postęp listy serwis synchronizuj
settings-find-on-hold =
    .words = wstrzymane pauza nieaktywne nieruszane dni
settings-find-language =
    .words = język tłumaczenie lokalizacja angielski polski language
settings-find-title-language =
    .words = tytuł romaji angielski japoński nazwa
settings-find-mode =
    .words = ciemny jasny system motyw noc tryb
settings-find-theme =
    .words = kolor kolory colour color terminal pulpit system motyw źródło kitty schemat base16 ciemny jasny wyróżnienie akcent
settings-find-text-size =
    .words = czcionka pismo tekst większy mniejszy powiększenie skala czytanie dostępność
settings-find-density =
    .words = kompaktowy wygodny odstępy rozmiar gęstość
settings-find-poster-size =
    .words = karty mały średni duży plakat
settings-find-grid-display =
    .words = kompaktowa przestronna siatka karty plakaty tytuły pod widok układ
settings-find-out-now =
    .words = emisja już wyszło karty lista wiersze styl baner plakaty
settings-find-out-now-cards =
    .words = emisja już wyszło siatka kolumny wiersze układ
settings-find-reduce-motion =
    .words = animacja dostępność ruch
settings-find-app-icon =
    .words = logo launcher dok pasek zadań okno ciemna ikona
settings-find-skip-intros =
    .words = opening op automatycznie pomiń aniskip rozdziały intro
settings-find-skip-outros =
    .words = ending ed napisy końcowe automatycznie pomiń aniskip outro
settings-find-mpv-settings =
    .words = mpv.conf konfiguracja zaawansowane mpv
settings-find-discord =
    .words = discord rich presence status profil
settings-find-next-episode =
    .words = następny przycisk tytuł autoodtwarzanie koniec
settings-find-subtitle-languages =
    .words = język ścieżka napisy
settings-find-audio-languages =
    .words = język ścieżka dubbing japoński dźwięk
settings-find-start-over =
    .words = reset domyślny styl napisów
settings-find-size =
    .words = skala napisy rozmiar
settings-find-position =
    .words = wysokość margines napisy położenie
settings-find-styled =
    .words = ass nadpisz wymuś styl
settings-find-font =
    .words = krój czcionka
settings-find-text-colour =
    .words = kolor tekst colour color
settings-find-outline =
    .words = obramowanie obrys kontur
settings-find-background =
    .words = tło ramka przezroczystość krycie
settings-find-bold =
    .words = grubość pogrubienie
settings-find-keys-player =
    .words = klawiatura skróty klawisze skróty klawiszowe
settings-find-keys-player-around =
    .words = klawiatura skróty pełny ekran następny poprzedni odcinek wstecz
settings-find-keys-around =
    .words = klawiatura skróty wstecz dalej prawy przycisk menu pełny ekran
settings-find-keys-anywhere =
    .words = klawiatura skróty klawisze skróty klawiszowe ustawienia zakończ wyjdź
settings-find-torrent-client =
    .words = qbittorrent hasło użytkownik adres webui seedbox klient torrent
settings-find-next-few =
    .words = stopniowe pobieranie odcinki do przodu usuń obejrzane zachowaj miejsce na dysku
settings-find-seeding =
    .words = wysyłanie wysyłaj seed seeding upload ratio współczynnik torrent pokoje
settings-find-unsubscribe =
    .words = czyszczenie kanały zakończone subskrypcja anuluj
settings-find-delete-watched =
    .words = usuń obejrzane ukończone seriale zwolnij miejsce dysk wyczyść kosz
settings-find-last-search =
    .words = pobieranie zapytanie zapamiętaj wyszukiwanie
settings-find-search-sources =
    .words = endpointy kanały konfiguracja źródła
settings-find-source-lists =
    .words = repo repozytorium endpoint podpisane endpointy jackett prowlarr lista źródeł
settings-find-share-tailscale =
    .words = telefon android tailnet zdalny host tailscale udostępnij
settings-find-stream =
    .words = przesyłanie odtwarzanie cast odcinki telefon pliki stream
settings-find-devices =
    .words = zaufaj zaufane wyłącz zablokuj urządzenie tailscale
settings-find-paired =
    .words = sparuj parowanie sparowane rozparuj telefon urządzenie usuń kod
settings-find-back-up =
    .words = eksport kopia zapasowa backup plik json
settings-find-restore =
    .words = import przywróć plik json
settings-find-image-cache =
    .words = plakaty wyczyść obrazy dysk pamięć podręczna cache
settings-find-files =
    .words = baza danych dane konfiguracja cache folder ścieżka pliki
settings-find-help-folders =
    .words = pomoc folder układ nazwy odcinki sezony filmy pliki struktura
settings-find-help-else =
    .words = pomoc konfiguracja wprowadzenie przewodnik zgłoś błąd problem zgłoszenie
settings-find-version =
    .words = wersja kompilacja build co nowego changelog lista zmian
settings-find-setup =
    .words = pierwsze uruchomienie przewodnik wprowadzenie konfiguracja od nowa
settings-find-updates =
    .words = stabilny nightly kanał sprawdź aktualizacje
settings-find-developer-options =
    .words = debug pomiar czasu deweloper
settings-find-ratings =
    .words = imdb podziękowania źródło ocen
settings-find-tmdb =
    .words = tmdb themoviedb podziękowania źródło filmy kino
settings-find-usage =
    .words = dziennik użycia telemetria analityka statystyki wyślij eksport
settings-find-licenses =
    .words = open source licencje gpl prawne
settings-find-privacy-policy =
    .words = polityka prywatności prawne
settings-find-supporters =
    .words = wesprzyj dotacja patreon ko-fi kofi sponsor discord
settings-find-time-format =
    .words = zegar czas 12h 24h godzina format am pm
settings-find-date-format =
    .words = data kalendarz rrrr yyyy mm dd format
settings-find-update-after-watching =
    .words = auto oznacz aktualizuj postęp tracker obejrzane
settings-find-open-menu-on-add =
    .words = śledzenie menu dodaj biblioteka zapytaj
settings-find-show-airing-time =
    .words = następny odcinek emisja odliczanie harmonogram czas
settings-find-show-recommended =
    .words = polecane dla ciebie odkrywanie start ukryj pokaż

## SettingsDownloadsTab

settings-downloads-title = Pobieranie
settings-downloads-torrent-trying = Próba połączenia z { $client }.
settings-downloads-torrent-answered = Połączono z { $client } { $version }.
settings-downloads-torrent-failed = { $client } nie odpowiada. Sprawdź adres i hasło powyżej i przetestuj znowu.
settings-downloads-torrent-untried = Jeszcze nie sprawdzono.
settings-downloads-password-saved = Hasło dla tego klienta jest tu zapisane.
settings-downloads-password-anirss = Używa hasła zapisanego przez pomocnika wyszukiwania; zapisz tu własne, aby od niego nie zależeć.
settings-downloads-password-none = Brak zapisanego hasła. Klient, który pomija logowanie dla tego komputera, go nie potrzebuje.
settings-downloads-torrent-title = Klient torrentów
settings-downloads-which-client = Który klient
settings-downloads-pick-for-me = Auto
settings-downloads-my-own = Mój własny
settings-downloads-built-in = Wbudowany
settings-downloads-add-client = Dodaj
settings-downloads-name = Nazwa
settings-downloads-name-placeholder = Nazwany od adresu
settings-downloads-address = Adres
settings-downloads-username = Nazwa użytkownika
settings-downloads-password = Hasło
settings-downloads-secret-saved = Zapisane
settings-downloads-secret-unset = Nie ustawiono
settings-downloads-save-to = Zapisuj w
settings-downloads-save-to-client = Własny folder qBittorrenta
settings-downloads-save-to-reset = Przywróć
settings-downloads-save-to-pick = Zapisuj pobrane w
settings-downloads-connection = Połączenie
settings-downloads-details = Szczegóły
settings-downloads-details-torrent = Błąd zwrócony przez { $client }.
settings-downloads-test-trying = Próba
settings-downloads-test-save = Zapisz i testuj
settings-downloads-test = Testuj
settings-downloads-roll-title = Pobieranie stopniowe
settings-downloads-roll-big = Włączaj automatycznie dla długich seriali
settings-downloads-roll-ahead = Odcinki do przodu
# The unit after a slider's number: "12 episodes"
settings-downloads-unit-episodes = odc.
settings-downloads-roll-over = Pobieraj stopniowo seriale dłuższe niż
settings-downloads-roll-watched = Obejrzane odcinki
settings-downloads-roll-delete = Usuń obejrzane odcinki
settings-downloads-keep-behind = Obejrzane odcinki do zachowania
settings-downloads-seeding-title = Wysyłanie
settings-downloads-seeding-rooms = Pokoje wspólnego oglądania
settings-downloads-disk-title = Miejsce na dysku
settings-downloads-watched-on-disk = Obejrzane odcinki na dysku
settings-downloads-watched-none = Brak
settings-downloads-subscriptions-title = Subskrypcje i wyszukiwania
settings-downloads-last-search = Zapamiętaj ostatnie wyszukiwanie
settings-downloads-prune = Anuluj subskrypcje zakończonych seriali
settings-downloads-magnet = Linki magnet
settings-downloads-magnet-anibeam = Otwiera je Anibeam
settings-downloads-magnet-other = Otwiera je inna aplikacja
settings-downloads-magnet-none = Nic ich nie otwiera
settings-downloads-magnet-use = Otwieraj w Anibeam
settings-downloads-unsaved = Niezapisane zmiany
settings-downloads-discard = Odrzuć

## SettingsDeveloperTab

settings-developer-title = Deweloper
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds } s
settings-developer-switches = Przełączniki
settings-developer-load-images = Wczytuj obrazy
settings-developer-overlay = Nakładka wczytywania stron
settings-developer-hitboxes = Nakładka hitboxów (F3, G)
settings-developer-read-cache = Zachowuj odczyty biblioteki
settings-developer-poster-pool = Rozgrzewaj plakaty w tle
settings-developer-options = Opcje deweloperskie
settings-developer-memory = Pamięć
settings-developer-memory-unknown = Ten system nie podaje, ile pamięci używa aplikacja.
settings-developer-in-use = W użyciu
settings-developer-peak = Szczyt
settings-developer-heap = Sterta
settings-developer-files-mapped = Zmapowane pliki
settings-developer-threads = Wątki
settings-developer-give-back = Zwolnij pamięć
settings-developer-released = { $before } do { $after }
settings-developer-free-now = Zwolnij teraz
settings-developer-images-total = Obrazy od startu
settings-developer-images-total-line = Zdekodowano: { $decodes }, { $pixels } pikseli z { $disk } na dysku, { $ms } ms
settings-developer-loads = Wczytania stron
settings-developer-touring = Pomiar, { $at } z { $steps }
settings-developer-tour = Zmierz każdą stronę
settings-developer-copy-report = Kopiuj raport
settings-developer-col-page = Strona
settings-developer-col-built = Zbudowano
settings-developer-col-painted = Narysowano
settings-developer-col-settled = Ustalono
settings-developer-col-calls = Wywołania, dane
settings-developer-col-decodes = Dekodowania, czas, piksele
settings-developer-col-items = Elementy
settings-developer-col-offscreen = Obrazy poza widokiem
settings-developer-col-memory = Pamięć
settings-developer-load-no-images = { $page }, bez obrazów
settings-developer-offscreen-of = { $offscreen } z { $total }
settings-developer-loads-empty = Otwórz dowolną stronę, a pojawi się tutaj.
settings-developer-load-images-off = { $page }, obrazy wyłączone
settings-developer-load-frames = Klatki narysowane podczas wczytywania: { $frames }; najdłuższa przerwa między klatkami: { $gap }.
settings-developer-load-frames-timed-out = Klatki narysowane podczas wczytywania: { $frames }; najdłuższa przerwa między klatkami: { $gap }. Przestano czekać na obrazy po 15 s.
settings-developer-built = Zbudowano
settings-developer-settled = Ustalono
settings-developer-core-data = Dane z rdzenia
settings-developer-pixels = Zdekodowane piksele
settings-developer-page-items = Elementy na stronie
settings-developer-cached-images = Obrazy już w pamięci
settings-developer-calls = Wywołania rdzenia, od najwolniejszych
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  z pamięci
settings-developer-call = { $name }  { $ms } ms  { $size }  rdzeń { $core }, do QML { $qml }
settings-developer-decodes = Najwolniejsze dekodowania
settings-developer-decodes-line = Dekodowania jedno po drugim w wątku obrazów: { $count }, { $span } od pierwszego do ostatniego; zażądano: { $requests }, już zdekodowane: { $cached }, zablokowane: { $blocked }
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } do { $w }x{ $h }  { $size }
settings-developer-decodes-none = Nic nie dekodowano: każdy obraz był już w pamięci.
settings-developer-images-were-off = Obrazy były wyłączone.
settings-developer-scene = Z czego składa się strona
settings-developer-scene-line = Elementy: { $items }, poza oknem: { $offscreen }; teksty: { $texts }, kształty: { $shapes }, ikony: { $icons }; obrazy: { $images }, poza oknem: { $imagesOffscreen }, zajmują { $size }
settings-developer-copy-load = Kopiuj to wczytanie
settings-developer-tour-title = Każda strona, z obrazami i bez
settings-developer-col-built-on = Zbudowano, obrazy wł.
settings-developer-col-built-off = Zbudowano, obrazy wył.
settings-developer-col-settled-on = Ustalono, wł.
settings-developer-col-settled-off = Ustalono, wył.
settings-developer-col-decodes-time = Dekodowania, czas
settings-developer-col-data = Dane
settings-developer-tour-peak = Szczyt pamięci podczas pomiaru { $size }
settings-developer-events = Zdarzenia
settings-developer-event-rate = { $kind } { $count }/min, { $size }
settings-developer-events-filter = Filtruj po słowach, rodzaju lub etapie
settings-developer-event-plain = { $message }   (zwykły: { $plain })
settings-developer-copy-events = Kopiuj zdarzenia

## SettingsKeysTab

settings-keys-title = Klawiatura
settings-keys-player = W odtwarzaczu
settings-keys-player-around = Poruszanie się w odtwarzaczu
settings-keys-around = Poruszanie się
settings-keys-anywhere = Wszędzie

## KeyHelp

key-help-title = Skróty klawiszowe
key-help-group-playback = Odtwarzanie
key-help-group-navigation = Nawigacja
key-help-group-library = Biblioteka
# Key names on the chips. " / " splits one chip into two, so keep it between keys.
key-help-key-space = Spacja / K
key-help-key-left-right = Lewo / Prawo
key-help-key-ctrl-right = Ctrl+Prawo
key-help-key-backspace = Backspace
key-help-key-up-down = Góra / Dół
key-help-key-hold = Przytrzymaj obraz
key-help-key-page = Page Up / Page Down
key-help-key-home-end = Home / End
key-help-key-escape = Esc
key-help-key-alt-left = Alt+Lewo
key-help-key-alt-right = Alt+Prawo
key-help-key-shift-f10 = Shift+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / lub Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+Spacja
key-help-key-shift-space = Shift+Spacja
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = Odtwórz lub wstrzymaj
key-help-seek-5 = Przewiń o 5 s
key-help-seek-10 = Przewiń o 10 s
key-help-skip = Pomiń intro lub outro albo przeskocz o 90 s
key-help-frame-step = Jedna klatka wstecz lub do przodu
key-help-speed = Wolniej lub szybciej, co 0,25
key-help-normal-speed = Normalna prędkość
key-help-volume = Głośność w górę lub w dół o 5
key-help-mute = Wycisz
key-help-subtitles-toggle = Włącz lub wyłącz napisy
key-help-subtitle-delay = Opóźnienie napisów 100 ms wcześniej lub później
key-help-audio-delay = Opóźnienie dźwięku 100 ms wcześniej lub później
key-help-hold-speed = Prędkość 2× po przytrzymaniu
key-help-screenshot = Zapisz zrzut ekranu w Obrazach
key-help-episode = Następny lub poprzedni odcinek
key-help-chapter = Poprzedni lub następny rozdział
key-help-start-end = Przejdź na początek lub do outro
key-help-fullscreen = Pełny ekran
key-help-escape-player = Zamknij to, co otwarte, wyjdź z pełnego ekranu albo opuść odtwarzacz
key-help-toggle-list = Pokaż lub ukryj tę listę
key-help-library-search = Biblioteka i wyszukiwanie
key-help-search-page = Szukaj na tej stronie
key-help-activity = Aktywność
key-help-settings = Ustawienia
key-help-quit = Zakończ
key-help-forward = Dalej
key-help-escape-app = Zamknij to, co otwarte, albo wróć
key-help-context-menu = Menu prawego przycisku
key-help-pick-card = Zaznacz kartę, aby działać na wielu
key-help-pick-range = Zaznacz wszystkie karty aż do tej
key-help-pick-all = Zaznacz wszystkie widoczne karty

## SettingsAboutTab

settings-about-title = Informacje
settings-about-update-failed = Aktualizacja się nie zakończyła. Spróbuj ponownie albo pobierz ją ze strony wydania.
settings-about-update-ready = { $version } jest gotowa do instalacji.
settings-about-update-command = Dostępna jest wersja { $version }. Zaktualizuj poleceniem { $command }
settings-about-update-progress = { $headline }, { $detail }
settings-about-update-source = Dostępna jest wersja { $version }. Ta kopia jest zbudowana ze źródeł: pobierz zmiany i przebuduj.
settings-about-update-elsewhere = Dostępna jest wersja { $version }, bez instalatora dla tego komputera.
settings-about-version = Wersja
settings-about-build = Anibeam { $build }
settings-about-whats-new = Co nowego
settings-about-install = Zainstaluj { $version }
settings-about-setup = Konfiguracja
settings-about-run-setup = Uruchom konfigurację ponownie
settings-about-updates = Aktualizacje
settings-about-stable = Stabilny
settings-about-nightly = Nightly
settings-about-check-now = Sprawdź teraz
settings-about-developer = Opcje deweloperskie
settings-about-credits = Podziękowania
settings-about-usage = Dziennik użycia
settings-usage-keep = Prowadź lokalny dziennik użycia
settings-usage-summary = { $days ->
    [one] { $days } dzień
    [few] { $days } dni
    [many] { $days } dni
   *[other] { $days } dnia
}, { $events ->
    [one] { $events } wpis
    [few] { $events } wpisy
    [many] { $events } wpisów
   *[other] { $events } wpisu
}
settings-usage-empty = Jeszcze nic nie zapisano
settings-usage-download = Pobierz
settings-usage-filter = Dziennik użycia (*.json)
settings-usage-send = Pobierz i wyślij
settings-usage-clear = Wyczyść
settings-usage-clear-confirm = Wyczyścić dziennik użycia?
settings-usage-preview-title = Co zostanie wysłane
settings-usage-preview-send = Wyślij raz
settings-usage-saved = Zapisano w { $path }
settings-usage-sent = Dziennik użycia wysłany. Dziękujemy.
settings-usage-send-failed = Nie udało się wysłać dziennika użycia: { $error }
settings-usage-send-not-started = Nie udało się rozpocząć wysyłania. Plik zapisano w { $path }
settings-usage-cleared = Dziennik użycia wyczyszczony
settings-about-ratings = Oceny
settings-about-ratings-helper = Information courtesy of IMDb (https://www.imdb.com). Used with permission.
settings-about-series-helper = AniList i TVmaze. Szczegóły odcinków i grafiki z ani.zip na podstawie danych z AniDB i TheTVDB. Czasy pomijania z AniSkip.
settings-about-logos-credit = Przezroczyste logo dzięki uprzejmości fanart.tv
settings-about-tmdb-credit = Ten produkt korzysta z API TMDB, ale nie jest zatwierdzony ani certyfikowany przez TMDB.
settings-about-contribute = Współtworzenie
settings-about-help-contribute = Pomóż w rozwoju
settings-about-help-translate = Pomóż w tłumaczeniu
settings-about-legal = Informacje prawne i podziękowania
settings-about-licenses = Licencje open source
settings-about-privacy-policy = Polityka prywatności
settings-about-link-website = Strona WWW
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = Odtwarzacz
settings-tracking-title = Śledzenie
settings-tracking-behavior = Zachowanie
settings-tracking-update-after-watching = Aktualizuj postęp po obejrzeniu
settings-tracking-open-menu-on-add = Otwórz menu śledzenia po dodaniu do biblioteki
settings-tracking-show-airing-time = Pokazuj czas emisji następnego odcinka
settings-connections-title = Połączenia
settings-connections-tailnet-details = Adresy i urządzenia Tailnet
settings-connections-open-advanced = Otwórz w Zaawansowanych

## SettingsPluginsTab

settings-plugins-title = Wtyczki
settings-plugins-empty = Brak zainstalowanych wtyczek
settings-plugins-languages = Języki
settings-plugins-language-progress = Przetłumaczono { $done } z { $total }
settings-plugins-language-changes =
    { $count ->
        [one] 1 zmienione słowo
        [few] { $count } zmienione słowa
        [many] { $count } zmienionych słów
       *[other] { $count } zmienionego słowa
    }
settings-plugins-language-problems =
    { $count ->
        [one] 1 błąd w plikach
        [few] { $count } błędy w plikach
        [many] { $count } błędów w plikach
       *[other] { $count } błędu w plikach
    }
settings-plugins-open-folder = Otwórz folder języków
settings-browse-title = Przeglądanie
settings-browse-discovery = Odkrywanie
settings-browse-show-recommended = Pokazuj Polecane dla Ciebie
settings-browse-airing = Teraz w emisji
settings-appearance-datetime = Data i czas
settings-appearance-time-format = Format czasu
settings-appearance-date-format = Format daty
settings-appearance-format-system = Systemowy
settings-appearance-time-24h = 24-godzinny
settings-appearance-time-12h = 12-godzinny
settings-storage-title = Dane i pamięć
settings-security-title = Bezpieczeństwo i prywatność
settings-advanced-title = Zaawansowane
settings-advanced-tailnet = Tailnet
settings-supporters-title = Wspierający
settings-supporters-ways = Wesprzyj Anibeam
settings-supporters-coming-soon = Wkrótce
settings-supporters-contact = Społeczność
settings-supporters-join-discord = Dołącz do Discorda

## SettingsPlaybackTab

settings-playback-title = Odtwarzanie
settings-playback-skip-intros = Pomijaj intro
settings-playback-skip-intros-tip = Sam przeskakuje opening, gdy jego czas jest znany. Przycisk Cofnij przeniesie Cię z powrotem.
settings-playback-skip-outros = Pomijaj outro
settings-playback-skip-outros-tip = Sam przeskakuje ending i napisy końcowe, gdy ich czas jest znany. Przycisk Cofnij przeniesie Cię z powrotem.
settings-playback-name-next = Pokazuj tytuł następnego odcinka
settings-playback-name-next-tip = Po wyłączeniu przycisk następnego odcinka pod koniec pokazuje tylko numer, by uniknąć spoilerów.
settings-playback-crop-bars = Przycinaj czarne pasy
settings-playback-crop-bars-tip = Usuwa pasy zapisane w wideo, by obraz wypełniał więcej Twojego ekranu. Żadna część właściwego obrazu nie ginie.
settings-playback-languages = Języki
settings-playback-subtitle-languages = Języki napisów
settings-playback-subtitle-languages-tip = Każdy odcinek zaczyna się od pierwszego języka z Twojej listy, dla którego plik ma napisy.
settings-playback-audio-languages = Języki dźwięku
settings-playback-audio-languages-tip = Każdy odcinek zaczyna się od pierwszego języka mówionego z Twojej listy, jaki ma plik.
settings-playback-language-more = Więcej
settings-playback-language-up = Przesuń { $language } wyżej
settings-playback-language-remove = Usuń { $language }
settings-playback-language-files = { $count ->
    [one] { $count } plik: { $spellings }
    [few] { $count } pliki: { $spellings }
    [many] { $count } plików: { $spellings }
   *[other] { $count } pliku: { $spellings }
}
settings-playback-scan = Skanuj bibliotekę
settings-playback-scan-tip = Sprawdza, jakie języki napisów i dźwięku mają Twoje pliki wideo, by pokazać je do wyboru. Nie zmienia plików.
settings-playback-scan-stop = Zatrzymaj skanowanie
settings-playback-discord = Pokazuj na Discordzie, co oglądasz
settings-playback-discord-check-failed = Anibeam nie mógł teraz sprawdzić Discorda. Spróbuj za chwilę.
settings-playback-discord-unavailable = Ta wersja nie ma aplikacji Discord.
settings-playback-discord-connected = Połączono z Discordem
settings-playback-discord-not-connected = Nie połączono
settings-playback-discord-no-discord = Nie znaleziono Discorda
settings-playback-discord-refused = Discord odmówił: { $reason }
discord-ask-wants = { $name } chce dołączyć
discord-ask-start-room = Utwórz pokój
discord-ask-let-in = Wpuść
discord-ask-no = Nie
settings-playback-discord-blocked = Zablokowani na Discordzie
room-panel-discord = Na Discordzie
room-panel-discord-open = Otwarty
room-panel-discord-invite = Tylko z zaproszeniem
room-panel-control = Kto steruje odtwarzaniem
room-panel-control-everyone = Wszyscy
room-panel-control-host = Tylko gospodarz
room-panel-control-about = Ustala, kto może odtwarzać, wstrzymywać i przewijać dla całego pokoju
room-panel-control-about-episode = Tylko gospodarz wybiera, który odcinek ogląda pokój
settings-playback-advanced = Zaawansowane
settings-playback-my-mpv = Użyj moich ustawień mpv
settings-playback-no-mpv-conf = Nie znaleziono pliku ustawień mpv. Wpisz opcje w mpv.conf, a potem włącz to.

## SliderRow

# The spoken name of a slider whose number counts something: "On hold after, in days"
slider-row-spoken-unit = { $name }, w jednostkach: { $unit }
# The readout beside a slider: "60 days", "1.00 ×"
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = Konta
settings-accounts-syncing = Synchronizacja list
settings-accounts-synced = Listy zsynchronizowane
settings-accounts-lists = Twoje listy anime
settings-accounts-progress = Postęp
settings-accounts-main-list = Główna lista
settings-accounts-local-lists = Listy na tym komputerze
settings-accounts-local-lists-helper =
    { $count ->
        [one] Jeden serial ma
        [few] { $count } seriale mają
        [many] { $count } seriali ma
       *[other] { $count } seriali ma
    } status lub ocenę tylko tutaj.
settings-accounts-nothing-to-move = Nic do przeniesienia
settings-accounts-sync-now = Synchronizuj teraz
settings-accounts-move-on-hold = Przenoś do Wstrzymanych
settings-accounts-after-line = Dni bez odtworzenia odcinka
settings-accounts-days-unit = dni

## SettingsAccountsTab: the phone app

settings-phone-online = Online
settings-phone-offline = Offline
settings-phone-untrusted = Brak dostępu do tego komputera
settings-phone-stream = Przesyłaj odcinki
settings-phone-host-service = Usługa hosta
settings-tailnet-home-network = Udostępniaj w sieci domowej
settings-phone-not-running = Nie działa
settings-phone-running = Działa
settings-phone-copy-command = Kopiuj polecenie
settings-phone-command-copied = Skopiowano polecenie
# Tailscale ties the device to no person, so this computer cannot tell whose it is.
settings-phone-nobody = Brak dostępu: Tailscale nie zgłosił użytkownika tego urządzenia
# The people whose devices this computer serves, its own person first.
settings-phone-people = Osoby
# The chip on the person this computer belongs to.
settings-phone-own-profile = Profil tego komputera
# The owner's line: this computer plus how many of their other devices it serves.
settings-phone-person-own-devices =
    { $count ->
        [0] Ten komputer
        [one] Ten komputer i { $count } urządzenie
        [few] Ten komputer i { $count } urządzenia
        [many] Ten komputer i { $count } urządzeń
       *[other] Ten komputer i { $count } urządzenia
    }
# Anyone else's line: how many of their devices this computer serves.
settings-phone-person-devices =
    { $count ->
        [one] { $count } urządzenie
        [few] { $count } urządzenia
        [many] { $count } urządzeń
       *[other] { $count } urządzenia
    }
settings-phone-devices = Urządzenia w Twoim tailnecie
settings-phone-address-copied = Skopiowano adres

## SettingsConnectionsTab: host

settings-host-title = Host
settings-host-switch = Hostuj bibliotekę dla innych urządzeń
settings-host-starting = Uruchamianie
settings-host-stopping = Zatrzymywanie
settings-host-failed = Nie udało się uruchomić: { $reason }
settings-host-stop-failed = Nie udało się zatrzymać: { $reason }
settings-host-failed-unknown = nieznany błąd
settings-host-on-while-open = Hostuje tylko, gdy Anibeam jest otwarty
settings-host-running = Działa także po wylogowaniu i ponownym uruchomieniu
settings-host-running-session = Działa tylko podczas Twojej sesji
settings-host-reach = Urządzenia, które mogą oglądać
settings-host-reach-none = Brak innych urządzeń w Twoim tailnecie

## SettingsAboutTab: the questions people ask most

settings-about-help = Pomoc
settings-help-folders = Jak powinny wyglądać moje foldery?
settings-help-more = Coś innego?
settings-help-report = Zgłoś problem

## SettingsPlaybackTab: subtitles

settings-subtitles-title = Napisy
settings-subtitles-reset-done = Przywrócono domyślny styl napisów
settings-subtitles-size = Rozmiar
settings-subtitles-position = Położenie
settings-subtitles-top = Góra
settings-subtitles-middle = Środek
settings-subtitles-bottom = Dół
settings-subtitles-styled = Napisy ze stylem
settings-subtitles-styled-tip = Niektóre napisy mają własne czcionki, kolory i rozmiary. Wybierz, ile z tego zachować.
settings-subtitles-as-made = Styl twórcy
settings-subtitles-as-made-tip = Dokładnie tak, jak przygotował je twórca. Żadne z Twoich ustawień powyżej nie działa.
settings-subtitles-size-only = Mój rozmiar
settings-subtitles-size-only-tip = Zachowuje czcionki i kolory twórcy, ale używa Twojego rozmiaru i położenia.
settings-subtitles-mine = Mój styl
settings-subtitles-mine-tip = Używa Twojej czcionki, kolorów i rozmiaru dla wypowiedzi. Szyldy i napisy w kadrze zostają w stylu twórcy.
settings-subtitles-font = Czcionka
settings-subtitles-font-default = Domyślna
settings-subtitles-font-search = Szukaj czcionek
settings-subtitles-bold = Pogrubienie
settings-subtitles-text-colour = Kolor tekstu
settings-subtitles-outline = Obrys
settings-subtitles-outline-colour = Kolor obrysu
settings-subtitles-shadow = Cień
settings-subtitles-box = Tło napisów
settings-subtitles-start-over = Resetuj styl napisów
settings-subtitles-reset = Resetuj
privacy-hidden-name = Ukryte

## SettingsAboutTab: storage and backup

settings-data-backed-up = Kopia zapisana w { $path }
settings-data-restore-finished = Przywracanie zakończone
settings-data-images-removed =
    { $count ->
        [one] Usunięto { $count } obraz
        [few] Usunięto { $count } obrazy
        [many] Usunięto { $count } obrazów
       *[other] Usunięto { $count } obrazu
    }
# What the last restore did: the parts below, joined with commas, make one sentence
settings-data-summary = { $parts }.
settings-data-summary-folders =
    { $count ->
        [one] dodano { $count } folder
        [few] dodano { $count } foldery
        [many] dodano { $count } folderów
       *[other] dodano { $count } folderu
    }
settings-data-summary-series = utworzone seriale: { $count }
settings-data-summary-matches =
    { $count ->
        [one] zastosowano { $count } dopasowanie
        [few] zastosowano { $count } dopasowania
        [many] zastosowano { $count } dopasowań
       *[other] zastosowano { $count } dopasowania
    }
settings-data-summary-views =
    scalono { $views ->
        [one] { $views } wyświetlenie
        [few] { $views } wyświetlenia
        [many] { $views } wyświetleń
       *[other] { $views } wyświetlenia
    } i { $episodes ->
        [one] { $episodes } obejrzany odcinek
        [few] { $episodes } obejrzane odcinki
        [many] { $episodes } obejrzanych odcinków
       *[other] { $episodes } obejrzanego odcinka
    }
settings-data-summary-resume-points =
    { $count ->
        [one] scalono { $count } punkt wznowienia
        [few] scalono { $count } punkty wznowienia
        [many] scalono { $count } punktów wznowienia
       *[other] scalono { $count } punktu wznowienia
    }
settings-data-summary-accounts =
    { $count ->
        [one] zaimportowano { $count } konto listy
        [few] zaimportowano { $count } konta list
        [many] zaimportowano { $count } kont list
       *[other] zaimportowano { $count } konta list
    }
settings-data-summary-fixes =
    { $count ->
        [one] Zastosowano zapisane poprawki do { $count } pliku.
        [few] Zastosowano zapisane poprawki do { $count } plików.
        [many] Zastosowano zapisane poprawki do { $count } plików.
       *[other] Zastosowano zapisane poprawki do { $count } pliku.
    }
settings-data-summary-unavailable =
    { $count ->
        [one] { $count } folderu nie znaleziono na tym komputerze.
        [few] { $count } folderów nie znaleziono na tym komputerze.
        [many] { $count } folderów nie znaleziono na tym komputerze.
       *[other] { $count } folderu nie znaleziono na tym komputerze.
    }
settings-data-summary-left-out = Pominięto: { $fields }.
settings-data-backup = Kopia
settings-data-back-up-library = Zrób kopię biblioteki
settings-data-last-written = Ostatnio zapisano w { $path }
settings-data-open-folder = Otwórz folder
settings-data-private = Dołącz dane logowania, zapisane jako zwykły tekst
settings-data-restore-from = Przywróć z kopii
settings-data-image-cache = Pamięć obrazów
settings-data-cache-unmeasured = Nie udało się zmierzyć pamięci obrazów
settings-data-cache-size =
    { $count ->
        [one] { $size } w { $count } obrazie
        [few] { $size } w { $count } obrazach
        [many] { $size } w { $count } obrazach
       *[other] { $size } w { $count } obrazu
    }
settings-data-cache-empty = Brak zapisanych obrazów
settings-data-remove-images =
    { $count ->
        [one] Usunąć { $count } obraz?
        [few] Usunąć { $count } obrazy?
        [many] Usunąć { $count } obrazów?
       *[other] Usunąć { $count } obrazu?
    }
settings-data-files = Gdzie Anibeam trzyma pliki
settings-data-files-database = Baza biblioteki
settings-data-files-data = Dane
settings-data-files-settings = Ustawienia
settings-data-files-cache = Pamięć podręczna
settings-data-backup-filter = Kopia Anibeam (*.json)
settings-data-all-files-filter = Wszystkie pliki (*)
settings-data-backing-up = Tworzenie kopii
settings-data-restoring = Przywracanie

## SettingsLibraryTab

settings-library-title = Biblioteka
settings-library-not-scanned = Jeszcze nie skanowano
settings-library-scan-nothing-changed = Nic się nie zmieniło
settings-library-scan-added = Dodano: { $count }
settings-library-scan-changed = Zmieniono: { $count }
settings-library-scan-removed = Usunięto: { $count }
# The last scan of one folder: "Anime: 3 added, 1 removed"
settings-library-scan-in-folder = { $folder }: { $what }
settings-library-tried-first = Najpierw
settings-library-tried-second = Jako drugi
settings-library-tried-third = Jako trzeci
settings-library-tried-fourth = Jako czwarty
settings-library-tried-nth = Jako { $number }.
settings-library-folders = Foldery
settings-library-rescan-started = Ponowne skanowanie ruszyło
settings-library-load-failed = Nie udało się odczytać folderów
settings-library-scanned = Skanowano { $when }
settings-library-add-a-folder = Dodaj folder
settings-library-scan-all = Skanuj wszystko
settings-library-scan-started = Skanowanie ruszyło
settings-library-matching = Dopasowywanie
settings-library-try-first = Najpierw
settings-library-check-matches = Sprawdź dopasowania
settings-library-show-hidden = Pokaż ukryte seriale
settings-library-hidden-from-airing = Ukryte w Teraz w emisji
settings-library-hidden-from-airing-empty = Jeszcze nic
settings-library-show-again = Pokaż ponownie
settings-hidden-airing-filter = Filtruj tytuły
settings-hidden-airing-ended =
    { $count ->
        [one] Jeden serial, który przestał być emitowany, zniknął z listy
        [few] { $count } seriale, które przestały być emitowane, zniknęły z listy
       *[other] { $count } seriali, które przestały być emitowane, zniknęło z listy
    }
settings-library-calendar-feed = Godziny emisji w kalendarzu
settings-library-calendar-file = Plik kalendarza
settings-library-path-copied = Skopiowano ścieżkę
settings-library-open-folder = Otwórz folder
settings-library-notifications = Powiadomienia
settings-library-shows = Seriale
settings-library-notify-new = Powiadamiaj o nowych odcinkach
settings-library-folder-added = Dodano folder, skanowanie

## SettingsAppearanceTab

settings-appearance-language = Język
settings-appearance-title-language = Pokazuj tytuły w
settings-appearance-series-logos = Pokazuj logo zamiast tytułów
settings-appearance-logo-language = Język logo
settings-appearance-logo-language-titles = Jak tytuły
settings-appearance-logo-language-english = Angielski
settings-appearance-logo-language-japanese = Japoński
settings-appearance-fanart-key = Klucz fanart.tv
settings-appearance-fanart-key-placeholder = Klucz osobisty
settings-appearance-fanart-key-saved = Klucz zapisany
settings-appearance-fanart-key-removed = Klucz usunięty
settings-appearance-title-language-english = Angielski
# $language is the system's language in its own name ("Dansk")
settings-appearance-language-system = Jak w systemie ({ $language })
settings-appearance-text-smaller = Mniejszy
settings-appearance-text-normal = Normalny
settings-appearance-text-large = Duży
settings-appearance-text-larger = Większy
settings-appearance-text-largest = Największy
settings-appearance-title = Wygląd
settings-appearance-mode = Tryb
settings-appearance-mode-dark = Ciemny
settings-appearance-mode-light = Jasny
settings-appearance-mode-system = Systemowy
settings-appearance-theme-desktop = Pulpit
settings-appearance-theme = Motyw
settings-theme-create = Stwórz własny
settings-theme-edit = Edytuj motyw
settings-theme-name = Nazwa
settings-theme-default-name = Mój motyw
settings-theme-background = Tło
settings-theme-accent = Akcent
settings-theme-more = Więcej kolorów
settings-theme-surface = Panele
settings-theme-raised = Uniesione panele
settings-theme-lines = Linie
settings-theme-text = Tekst
settings-theme-text-dim = Przygaszony tekst
settings-theme-red = Czerwony
settings-theme-orange = Pomarańczowy
settings-theme-yellow = Żółty
settings-theme-green = Zielony
settings-theme-teal = Morski
settings-theme-blue = Niebieski
settings-theme-purple = Fioletowy
settings-theme-hue = Barwa
settings-theme-shade = Odcień
settings-theme-hex = Kod koloru
settings-theme-delete-ask = Usunąć { $name }?
settings-theme-taken-light = { $name } ma już jasną wersję
settings-theme-taken-dark = { $name } ma już ciemną wersję
settings-theme-save-failed = Nie udało się zapisać motywu
settings-appearance-app-icon = Ikona aplikacji
settings-appearance-icon-default = Domyślna
settings-appearance-icon-default-name = Domyślna ikona aplikacji
settings-appearance-icon-dark = Ciemna
settings-appearance-icon-dark-name = Ciemna ikona aplikacji
settings-appearance-size-motion = Rozmiar i ruch
settings-appearance-text-size = Rozmiar tekstu
settings-appearance-density = Gęstość
settings-appearance-density-compact = Kompaktowa
settings-appearance-density-normal = Normalna
settings-appearance-density-comfortable = Przestronna
settings-appearance-poster-size = Rozmiar plakatów
settings-appearance-poster-small = Mały
settings-appearance-poster-medium = Średni
settings-appearance-poster-large = Duży
settings-appearance-grid-display = Tytuły
settings-appearance-grid-compact = Na plakacie
settings-appearance-grid-comfortable = Pod plakatem
settings-appearance-out-now = Styl „Już wyszło” w Teraz w emisji
settings-appearance-out-now-cards = Karty
settings-appearance-out-now-list = Lista
settings-appearance-out-now-grid = Rozmiar siatki „Już wyszło”
# A grid of cards, columns by rows: "4 × 2"
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = Ruch
settings-appearance-motion-full = Pełny
settings-appearance-motion-reduced = Ograniczony

## FeedPage

feed-title = Aktualności
feed-aired = { $episode } wyemitowany { $when }
feed-downloaded = Plik pobrany { $when }
feed-section-this-week = Ten tydzień
feed-section-earlier = Wcześniej
feed-latest-out = Ostatni wyszedł { $when }
feed-section-coming-soon = Wkrótce
feed-this-week-count = W tym tygodniu: { $count }
feed-section-everything-else = Wszystko inne
feed-out-this-week = Wychodzi w tym tygodniu: { $count }
feed-nothing-scheduled = Jeszcze nic nie zaplanowano.
feed-next = Następny: { $title } za { $countdown }
feed-nothing-new = Nic nowego w tym tygodniu.
feed-new-this-week =
    { $count ->
        [one] { $count } nowy odcinek w tym tygodniu.
        [few] { $count } nowe odcinki w tym tygodniu.
        [many] { $count } nowych odcinków w tym tygodniu.
       *[other] { $count } nowego odcinka w tym tygodniu.
    }
feed-sort-recent = Ostatnio wydane
feed-sort-upcoming = Wkrótce
feed-failed-title = Aktualności się nie wczytały
feed-empty-title = Jeszcze nic tu nie ma
feed-add-folder = Dodaj folder
feed-airing-now = Teraz w emisji

## RecommendedPage

recommended-title = Polecane dla Ciebie
recommended-ranked-minutes = Ułożono { $minutes } min temu
recommended-ranked-hours = Ułożono { $hours } godz. temu
recommended-ranked-days = Ułożono { $days } d temu
recommended-scope-name = Polecane z
recommended-scope-all = Wszystko
recommended-scope-library = W bibliotece
recommended-scope-list = Na liście
recommended-ranking = Układanie
recommended-rank-again = Ułóż ponownie
recommended-no-scores-title = Najpierw oceń kilka seriali
recommended-no-list-title = Jeszcze nie ma z czego się uczyć
recommended-never-fitted-title = Układanie Twoich seriali
recommended-nothing-left-title = Nic tu nie zostało

## MoveListsSheet

move-lists-moving =
    { $count ->
        [one] Przenoszenie 1 serialu do { $site }
        [few] Przenoszenie { $count } seriali do { $site }
        [many] Przenoszenie { $count } seriali do { $site }
       *[other] Przenoszenie { $count } seriali do { $site }
    }
move-lists-score = ocena { $score }
move-lists-title = Przenieś swoją listę do { $site }
move-lists-head-show = Serial
move-lists-head-here = Na tym komputerze
move-lists-head-tracker = Teraz w { $site }
move-lists-nothing = Brak
move-lists-not-on-list = Poza listą
move-lists-not-now = Nie teraz
move-lists-move =
    { $count ->
        [one] Przenieś 1 serial
        [few] Przenieś { $count } seriale
        [many] Przenieś { $count } seriali
       *[other] Przenieś { $count } seriali
    }

## StatsPage

stats-title = Statystyki
stats-month-jan = Sty
stats-month-feb = Lut
stats-month-mar = Mar
stats-month-apr = Kwi
stats-month-may = Maj
stats-month-jun = Cze
stats-month-jul = Lip
stats-month-aug = Sie
stats-month-sep = Wrz
stats-month-oct = Paź
stats-month-nov = Lis
stats-month-dec = Gru
stats-nothing-yet = Jeszcze nic
stats-ranked-episodes =
    { $count ->
        [one] { $count } odc.
        [few] { $count } odc.
        [many] { $count } odc.
       *[other] { $count } odc.
    }
stats-empty-title = Jeszcze nic nie obejrzano
stats-open-library = Biblioteka
stats-hours-watched = godzin oglądania
stats-episodes-label =
    { $count ->
        [one] odcinek
        [few] odcinki
        [many] odcinków
       *[other] odcinka
    }
stats-series-finished = ukończone seriale
stats-none = Brak
stats-busiest-month = najaktywniejszy miesiąc
stats-by-month = Według miesięcy
stats-month-hours = { $hours } h
stats-top-genres = Ulubione gatunki
stats-top-studios = Ulubione studia
stats-seasons-watched = Obejrzane sezony
stats-most-watched = Najczęściej oglądane
stats-recap-title = Mój rok w anime
stats-recap-hours = godzin
stats-recap-episodes = odcinków
stats-recap-top-genre = ulubiony gatunek
stats-save-image = Zapisz jako obraz
stats-save-dialog-title = Zapisz podsumowanie
stats-save-filter-png = Obraz PNG (*.png)
stats-recap-saved = Zapisano podsumowanie
stats-recap-save-failed = Nie udało się zapisać podsumowania
stats-score-distribution = Rozkład ocen
stats-average-score = Średnia { $score }

## TrackerRow

tracker-row-connected = Połączono jako { $user }, synchronizacja { $when }
tracker-row-unknown-user = ?
tracker-row-never = nigdy
tracker-row-waiting = Czekam, aż zatwierdzisz w przeglądarce
tracker-row-not-connected = Nie połączono
tracker-row-link = Połącz
tracker-row-open-again = Otwórz ponownie
tracker-row-open-again-tip = Otwórz ponownie stronę logowania
tracker-row-disconnect = Rozłącz
tracker-row-disconnect-question = Rozłączyć { $name }? Twoje logowanie zostanie usunięte.
tracker-row-secret-saved = Client secret dla tej aplikacji jest zapisany.
tracker-row-remove-secret = Usuń go
tracker-row-secret-removed = Usunięto client secret
tracker-row-add-secret = Dodaj client secret
tracker-row-secret-placeholder = Client secret
tracker-row-save-connect = Zapisz i połącz

## RemoveSheet

remove-unsubscribe-delete = Anuluj subskrypcję i usuń
remove-unsubscribe-torrents = Anuluj subskrypcję i usuń torrenty
remove-unsubscribe = Anuluj subskrypcję
remove-delete-files = Usuń razem z plikami
remove-torrents =
    { $count ->
        [one] Usuń torrent
        [few] Usuń torrenty
        [many] Usuń torrenty
       *[other] Usuń torrenty
    }
remove-also-torrents =
    { $count ->
        [one] Usuń też jego torrent
        [few] Usuń też jego { $count } torrenty
        [many] Usuń też jego { $count } torrentów
       *[other] Usuń też jego { $count } torrenta
    }
remove-also-torrents-keep-files =
    { $count ->
        [one] Usuń też jego torrent i zachowaj pliki
        [few] Usuń też jego { $count } torrenty i zachowaj pliki
        [many] Usuń też jego { $count } torrentów i zachowaj pliki
       *[other] Usuń też jego { $count } torrenta i zachowaj pliki
    }
remove-also-trash = Przenieś też { $where } do kosza
remove-also-delete = Usuń też { $where } na stałe na komputerze, na którym działa { $client }
remove-also-delete-and-trash = Usuń też { $where } na stałe na komputerze, na którym działa { $client }, i przenieś { $folder } do kosza
remove-files-default-where = to, co pobrały torrenty

## NotesSheet

notes-title = Notatki
notes-placeholder = Na czym stanęło, kto polecił, które wydanie pobrać
notes-over-limit = Za dużo znaków: { $count }

## RecommendationCard

recommendation-card-available = Dostępne
recommendation-card-open-library = Otwórz { $title } w bibliotece
recommendation-card-open-anilist = Otwórz { $title } w AniList

## SearchField

search-field-placeholder = Szukaj tytułów lub folderów
search-field-hint = / lub Ctrl+K
search-field-clear = Wyczyść wyszukiwanie

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent }%
recommended-hover-hidden-tags =
    { $count ->
        [one] Pasuje do ukrytego tagu, który lubisz
        [few] Pasuje do { $count } ukrytych tagów, które lubisz
        [many] Pasuje do { $count } ukrytych tagów, które lubisz
       *[other] Pasuje do { $count } ukrytych tagów, które lubisz
    }
recommended-hover-because = Bo oglądałeś

## PersonCard

person-card-unknown = Nieznany
person-card-role-main = Główna
person-card-role-supporting = Drugoplanowa
person-card-role-background = Tło
person-card-the-character = postać
person-card-open = Otwórz { $name } w AniList

## StatusDot

status-dot-on-list = Na Twojej liście: { $status }

## TrackerNudge

tracker-nudge-title = Oznaczaj odcinki na swojej liście anime, gdy oglądasz
tracker-nudge-connect-anilist = Połącz AniList
tracker-nudge-connect-mal = Połącz MyAnimeList
tracker-nudge-not-now = Nie teraz

## RecommendedCard

recommended-card-spoken = { $title }, { $percent } procent dla Ciebie
recommended-card-forecast = { $percent }%
recommended-card-in-library = W bibliotece

## InlineConfirm

inline-confirm-keep = Zostaw

## Tokens

tokens-cube-watched-tracked = Obejrzane, zapisane online
    .inline = obejrzane, zapisane online
tokens-cube-watched-here = Obejrzane tutaj, jeszcze nie zapisane
    .inline = obejrzane tutaj, jeszcze nie zapisane
tokens-cube-on-disk = Na dysku
    .inline = na dysku
tokens-cube-downloading = Pobieranie
    .inline = pobieranie
tokens-cube-missing = Brak
    .inline = brak
tokens-cube-error = Błąd
    .inline = błąd
tokens-cube-not-downloaded = Nie pobrano
    .inline = nie pobrano
tokens-cube-not-aired = Jeszcze nie wyemitowany
    .inline = jeszcze nie wyemitowany
tokens-cube-available = Dostępny
    .inline = dostępny
tokens-cube-picked = Wybrany do pobrania
    .inline = wybrany do pobrania
tokens-cube-already-on-disk = Już na dysku
    .inline = już na dysku
tokens-cube-no-release = Brak wydania
    .inline = brak wydania

## Card

card-not-interested = Nie interesuje
card-no-poster = Brak plakatu
card-tag-new = Nowe
card-tag-downloading = Pobieranie
card-tag-hidden = Ukryte
place-on-host = Na { $device }
place-also-on-host = Też na { $device }
place-on-hosts =
    { $count ->
        [one] Na { $count } komputerze
        [few] Na { $count } komputerach
        [many] Na { $count } komputerach
       *[other] Na { $count } komputerach
    }
place-also-on-hosts =
    { $count ->
        [one] Też na { $count } komputerze
        [few] Też na { $count } komputerach
        [many] Też na { $count } komputerach
       *[other] Też na { $count } komputerach
    }
downloads-target = Pobieraj na
downloads-target-here = To urządzenie
frame-send-to-host = Wyślij na { $device }
frame-sending-to-host = Wysyłanie na { $device }
frame-sent-to-host = { $device } ma Twój postęp
frame-sent-to-host-copied = { $device } ma odcinek i Twój postęp
send-to-host-title = Wyślij { $episode } na { $device }
send-to-host-progress = Twój postęp
send-to-host-copy = Skopiuj plik
send-to-host-send = Wyślij
card-watched-of = { $watched } z { $total }
card-watched-of-estimate = { $watched } z { $total }+
card-watched = Obejrzane: { $watched }
card-files =
    { $count ->
        [one] { $count } plik
        [few] { $count } pliki
        [many] { $count } plików
       *[other] { $count } pliku
    }
card-predicted = przewidywane { $time }
card-countdown-days = { $days } d { $hours } h
card-countdown-hours = { $hours } h { $minutes } min
card-countdown-minutes = { $minutes } min
card-season-span = S{ $season } { $span }
card-episode-next = Następny: odcinek { $number }

## PagePlaceholder

page-placeholder-coming-soon = Wkrótce

## ErrorLine

error-line-hide-details = Ukryj szczegóły
error-line-details = Szczegóły
error-line-details-tip = Pokaż dokładnie, co poszło nie tak, i skopiuj to
error-line-copied = Skopiowano.

## Readouts (apps/desktop/src/format.rs): times, countdowns and lengths

fmt-just-now = przed chwilą
fmt-now = teraz
fmt-ago = { $span } temu
fmt-in = za { $span }
fmt-seconds-short = { $n } s
fmt-minutes-short = { $n } min
fmt-hours-short = { $n } h
fmt-days-short = { $n } d
fmt-months-short = { $n } mies.
fmt-years-short = { $n } r.
fmt-years-months-short = { $years } r. { $months } mies.
# $h, $m and $s arrive as two digits ("04") after the first unit.
fmt-countdown-days = { $d } d { $h } h { $m } min
fmt-countdown-hours = { $h } h { $m } min
fmt-countdown-days-seconds = { $d } d { $h } h { $m } min { $s } s
fmt-countdown-hours-seconds = { $h } h { $m } min { $s } s
fmt-countdown-minutes-seconds = { $m } min { $s } s
fmt-runtime-minutes = { $m } min
fmt-runtime-hours = { $h } godz.
fmt-runtime-hours-minutes = { $h } godz. { $m } min
fmt-episode = Odcinek
# $size is already written with the language's decimal mark ("1,5")
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = Odcinki { $first }-{ $through }

## apps/desktop/src/problem.rs: every call error in a person's words, what happened and what to do

problem-report = Spróbuj ponownie. Jeśli to się powtarza, zgłoś to z dziennika aktywności.
problem-try-later = Spróbuj później.
problem-torrent-unreachable = Klient torrentów nie odpowiedział.
problem-torrent-unauthorized = Klient torrentów odrzucił logowanie.
problem-torrent-not-running = Klient torrentów nie działa.
problem-torrent-missing = Klient torrentów nie jest zainstalowany.
problem-torrent-failed = Klient torrentów nie mógł tego zrobić.
problem-downloads-unreachable-next = Upewnij się, że działa i że jego adres w Ustawieniach, w sekcji Pobieranie, jest poprawny.
problem-downloads-unauthorized-next = Sprawdź nazwę użytkownika i hasło w Ustawieniach, w sekcji Pobieranie.
problem-downloads-not-running-next = Uruchom go w Ustawieniach, w sekcji Pobieranie.
problem-downloads-missing-next = Otwórz Ustawienia, sekcję Pobieranie, aby go skonfigurować.
problem-trash = { -app-name } nie mógł przenieść plików do kosza.
problem-trash-next = Sprawdź, czy pliki należą do Ciebie i czy dysk nie jest tylko do odczytu.
problem-source-list = Ta lista źródeł nie zadziałała.
problem-source-list-next = Sprawdź jej adres w Ustawieniach, w sekcji Pobieranie, Listy źródeł.
# $name is a search source or a site, by its own name.
problem-remote-unreachable = { $name } nie odpowiedział.
problem-remote-unreachable-next = Witryna może nie działać. Spróbuj później albo przeszukaj inne źródło.
problem-remote-unauthorized = { $name } odrzucił klucz.
problem-remote-unauthorized-next = Zaktualizuj jego klucz w Ustawieniach, w sekcji Pobieranie, Listy źródeł.
problem-remote-failed = { $name } nie mógł tego zrobić.
problem-remote-failed-next = Spróbuj później albo przeszukaj inne źródło.
# $name is AniList, MyAnimeList, TVmaze and the like.
problem-provider-sign-in = { $name } odrzucił logowanie { -app-name }.
problem-provider-sign-in-next = Połącz go ponownie w Ustawieniach, w sekcji Konta.
problem-provider-turned-away = { $name } odmówił { -app-name } dostępu.
problem-provider-busy = { $name } jest teraz zajęty.
problem-provider-busy-next = Poczekaj minutę i spróbuj ponownie.
problem-provider-no-answer = { $name } nie odpowiedział.
problem-provider-no-answer-next = Sprawdź połączenie z internetem i spróbuj ponownie.
problem-provider-trouble = { $name } ma teraz problemy.
problem-provider-trouble-next = Spróbuj za kilka minut.
problem-provider-rejected = { $name } tego nie przyjął.
problem-not-found = { -app-name } nie może już tego znaleźć.
problem-not-found-next = Mogło zostać usunięte. Spróbuj wczytać stronę ponownie.
problem-invalid-next = Sprawdź to i spróbuj ponownie.
problem-unavailable = Ten folder jest teraz niedostępny.
problem-unavailable-next = Podłącz jego dysk albo sprawdź folder w Ustawieniach, w sekcji Biblioteka.
problem-not-connected = { $tracker } nie jest połączony.
problem-not-connected-next = Połącz go w Ustawieniach, w sekcji Konta.
problem-io = { -app-name } nie mógł odczytać ani zapisać pliku.
problem-io-next = Sprawdź, czy na dysku jest miejsce i czy folder należy do Ciebie, i spróbuj ponownie.
problem-storage = { -app-name } nie mógł zapisać biblioteki.
problem-storage-next = Sprawdź, czy na dysku jest miejsce, i spróbuj ponownie.
problem-keyring = Systemowy magazyn haseł nie odpowiedział.
problem-keyring-next = Odblokuj pęk kluczy pulpitu i spróbuj ponownie.
problem-unsupported = { -app-name } jeszcze tego tutaj nie umie.
problem-version = Ta kopia pochodzi z nowszego { -app-name }.
problem-version-next = Zaktualizuj { -app-name } w Ustawieniach, w sekcji Informacje, i zaimportuj ją ponownie.
problem-internal = Coś poszło nie tak w { -app-name }.
problem-downloading-next = Odtworzy się, gdy pobieranie się skończy.
problem-refused-hidden = Ten serial jest ukryty.
problem-refused-hidden-next = Najpierw przywróć go na jego stronie.
problem-refused-no-match = Ten serial nie jest jeszcze dopasowany.
problem-refused-no-match-next = Najpierw dopasuj go w Informacjach.
problem-refused-not-newer = Twoja lista jest już dalej niż ten odcinek.
problem-refused-extra = Ten plik to dodatek, nie odcinek.
problem-refused-unmatched = Ten plik nie jest powiązany z odcinkiem.
problem-refused-unmatched-next = Popraw to na stronie serialu, w sekcji Poprawki.
problem-refused-on-disk = Ten plik jest tylko na tym komputerze.

## apps/desktop/src/library_view.rs: the library page's section titles and the one fact under each
## (Dropped, On hold and Watching reuse status-* from core.ftl)

library-view-airing = W emisji
library-view-no-date = Bez daty
library-view-type-tv = TV
library-view-type-movies = Filmy
library-view-type-extras = OVA, ONA i specjale
library-view-type-music = Muzyka
library-view-type-unknown = Nieznane
# The Genre section for shows with no genre yet, most often because they are not matched.
library-view-no-genre = Niedopasowane
library-view-state-caught-up = Na bieżąco
library-view-state-in-progress = W trakcie
library-view-state-not-started = Nierozpoczęte
# $span is a short countdown: card-countdown-*.
library-view-next-episode = Następny odcinek za { $span }
library-view-in-progress = W trakcie: { $count }
library-view-not-started = Nierozpoczęte: { $count }
library-view-all-watched = Wszystko obejrzane
library-view-on-disk =
    { $count ->
        [one] { $count } odcinek
        [few] { $count } odcinki
        [many] { $count } odcinków
       *[other] { $count } odcinka
    } na dysku
library-view-dropped-on-disk =
    { $count ->
        [one] { $count } plik
        [few] { $count } pliki
        [many] { $count } plików
       *[other] { $count } pliku
    } wciąż na dysku

## apps/desktop/src/dbus/notify.rs: the desktop notification for a new episode
## (its Open button reuses action-open from core.ftl)

# $episode is the episode's number, $title the show's.
notify-episode-out = Wyszedł odcinek { $episode } serialu { $title }
notify-click-open = Kliknij, aby otworzyć w { -app-name }
notify-click-get = Kliknij, aby pobrać odcinki w { -app-name }
notify-get-episodes = Pobierz odcinki

## apps/desktop/src/nowplaying.rs: the second line a media widget shows while an episode plays

# $episode is episode-number from core.ftl ("Episode 12").
now-playing-show-episode = { $show }, { $episode }

## apps/desktop/src/dbus/inhibit.rs: why the screen stays on, as the desktop's power panel shows it

inhibit-reason = Odtwarzanie odcinka

## apps/desktop/src/bridge/door.rs: why a value a page sent cannot be used (an error's detail line)

door-not-a-choice = { $value } to nieprawidłowy wybór
door-tokens-op-empty = operacja tokens wymaga tokenów
door-not-a-refine-op = { $value } to nie operacja zawężania
door-limit-too-low = musi wynosić co najmniej 1, podano { $limit }
door-not-a-torrent-action = { $value } to nie akcja torrenta

## apps/desktop/src/bridge/shell.rs: the first-run starter folder and the update notice

# $folder is a path, $error the system's own reason.
shell-starter-folder-failed = Nie udało się utworzyć { $folder }: { $error }
shell-update-gone = { -app-name } { $version } nie jest już dostępny
privacy-show-content = Pokaż treść
privacy-blurred-content = Ukryta treść, kliknij, aby pokazać
settings-privacy-title = Prywatność
settings-privacy-mode = Rozmyj dane osobowe
settings-find-privacy =
    .words = prywatność tryb streamera rozmyj ukryj dane osobowe email imię tailscale urządzenia ip mac adres ścieżka nagrywanie
downloads-chip-client-private = Połączono
frame-about-episode = O odcinku
frame-about-file = O pliku
frame-about-film = O filmie
about-episode-title = Tytuł
about-episode-file-name = Nazwa pliku
about-episode-folder = Folder
about-episode-size = Rozmiar
about-episode-season = Sezon
about-episode-no-season = Brak
about-episode-episode = Odcinek
about-episode-extra = Dodatek
about-episode-torrent = Torrent
settings-privacy-off = Widoczne
settings-privacy-on = Rozmyte

## Watch together (#846)

onboarding-step-together = Wspólne oglądanie
onboarding-step-host = Host
onboarding-title-together = Oglądaj ze znajomymi
onboarding-title-host = Oglądaj na innych urządzeniach
onboarding-body-together = Utwórz pokój w odtwarzaczu i udostępnij jego kod. Każdy odtwarza własną kopię odcinka, a odtwarzanie, pauza i przewijanie pozostają zsynchronizowane.
onboarding-ready-together = Wspólne oglądanie
onboarding-ready-host = Host
onboarding-ready-host-on =
    { $count ->
        [0] Hostowanie włączone, brak innych urządzeń
        [one] { $count } urządzenie może oglądać
        [few] { $count } urządzenia mogą oglądać
        [many] { $count } urządzeń może oglądać
       *[other] { $count } urządzenia może oglądać
    }
onboarding-ready-host-pill = Wł.
tour-home-title = Start
tour-home-body = Twój punkt wyjścia. Wróć do przerwanego oglądania i zobacz bibliotekę na pierwszy rzut oka.
tour-open-library-title = Otwórz Bibliotekę
tour-open-library-body = Kliknij Biblioteka na lewym pasku, aby przeglądać wszystko w swoich folderach.
tour-library-tools-title = Filtruj i sortuj
tour-library-tools-body = Przeszukuj bibliotekę, filtruj według statusu oglądania lub sortuj według tytułu, oceny i ostatniej aktywności.
tour-open-airing-title = Sprawdź Teraz w emisji
tour-open-airing-body = Kliknij Emisja na lewym pasku, aby zobaczyć harmonogram tego sezonu.
tour-airing-title = W emisji w tym sezonie
tour-airing-body = Przeglądaj emitowane seriale, nadchodzące odcinki i wybieraj seriale do obserwowania.
tour-open-downloads-title = Otwórz Pobrane
tour-open-downloads-body = Kliknij Pobrane na lewym pasku, aby zarządzać wyszukiwaniami i subskrypcjami.
tour-downloads-title = Pobrane
tour-downloads-body = Przeszukuj źródła, obserwuj emitowane seriale dla automatycznego pobierania i sprawdzaj aktywne transfery.
tour-together-title = Wspólne oglądanie
tour-together-body = Utwórz lub dołącz do zsynchronizowanego pokoju Wspólnego oglądania ze znajomymi w dowolnej chwili.
tour-open-settings-title = Otwórz Ustawienia
tour-open-settings-body = Kliknij Ustawienia u dołu paska, aby dopasować Anibeam do siebie.
tour-settings-appearance-title = Wygląd
tour-settings-appearance-body = Wybierz motyw, tryb ciemny lub jasny, gęstość układu i język.
tour-settings-library-title = Foldery biblioteki
tour-settings-library-body = Dodawaj lub usuwaj foldery z anime i zarządzaj sposobem skanowania biblioteki.
tour-settings-tracking-title = Śledzenie
tour-settings-tracking-body = Połącz AniList lub MyAnimeList, aby obejrzane odcinki synchronizowały się automatycznie.
tour-settings-plugins-title = Wtyczki
tour-settings-plugins-body = Rozszerzaj Anibeam o opcjonalne wtyczki w dowolnej chwili. Wszystko gotowe do odkrywania.
tour-click-hint = Kliknij podświetlony przycisk (lub naciśnij Dalej)
tour-skip = Pomiń przewodnik
tour-next = Dalej
tour-done = Jasne
settings-about-tour = Przewodnik
settings-about-run-tour = Uruchom przewodnik
onboarding-together-you = Ty
onboarding-together-code = Kod pokoju
onboarding-together-episode = Twój serial, Odcinek 3
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = Twoja nazwa w pokojach
onboarding-together-in-sync = Zsynchronizowano
onboarding-host-this-computer = Ten komputer
onboarding-host-sharing = Udostępnianie przez Tailscale
onboarding-host-sample-phone = Telefon
onboarding-host-sample-laptop = Laptop
onboarding-host-get-tailscale = Pobierz Tailscale
rail-room = Wspólne oglądanie (Ctrl+J)
rail-room-in = W pokoju wspólnego oglądania (Ctrl+J)
rail-join-room = Dołącz do pokoju
rail-in-room = W pokoju
rail-support = Wesprzyj Anibeam
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = Oglądaj razem
player-chrome-room = Pokój, { $count ->
    [one] 1 osoba
    [few] { $count } osoby
    [many] { $count } osób
   *[other] { $count } osoby
}
player-chrome-back = Wstecz
player-chrome-previous = Poprzedni odcinek
player-chrome-no-previous = Brak poprzedniego odcinka
player-chrome-no-next = Brak następnego odcinka
player-chrome-play = Odtwórz
player-chrome-pause = Wstrzymaj
player-chrome-next = Następny odcinek
player-chrome-mute = Wycisz
player-chrome-unmute = Włącz dźwięk
player-chrome-more = Więcej
room-name-empty = Wpisz nazwę, którą zobaczą inni w pokoju.
room-name-bad = Ta nazwa nie działa. Użyj od 1 do 32 znaków.
room-error-not-found = Nie ma pokoju o tym kodzie. Sprawdź go z osobą, która go wysłała; pokój mógł zostać zamknięty.
room-error-full = Ten pokój jest pełny. Pokój mieści 10 osób.
room-error-unreachable = Nie udało się połączyć z serwerem pokojów. Sprawdź połączenie i spróbuj ponownie.
room-error-refused = Serwer pokojów odrzucił żądanie. Spróbuj ponownie za minutę.
room-error-proto = Ten pokój używa nowszej wersji wspólnego oglądania. Zaktualizuj { -app-name }, aby dołączyć.
room-error-not-in-room = Nie jesteś już w tym pokoju. Utwórz pokój lub dołącz do niego ponownie.
room-error-bad-code = Kod pokoju to 6 liter i cyfr, na przykład K7QM2X.
room-error-bad-relay = Serwer pokojów w Ustawieniach, w sekcji Odtwarzanie, nie jest prawidłowym adresem internetowym. Popraw go tam i spróbuj ponownie.
room-error-cannot-fetch = Gospodarz nie może teraz udostępnić tego odcinka. Spróbuj ponownie, gdy wróci do pokoju.
room-error-needs-episode = Ten serwer pokojów potrzebuje odcinka, by utworzyć pokój. Utwórz go z odtwarzacza.
room-error-not-host = Tylko gospodarz może zmienić, kto steruje odtwarzaniem.
room-panel-title = Wspólne oglądanie
room-panel-close = Zamknij
room-panel-reconnecting = Ponowne łączenie
room-panel-name-label = Twoja nazwa w pokojach
room-panel-name-placeholder = Twoja nazwa
room-panel-name-start = Utwórz pokój
room-panel-name-join = Dołącz do pokoju
room-panel-start = Utwórz pokój
room-panel-join-label = Kod pokoju
room-panel-join = Dołącz
room-panel-code-label = Kod pokoju
room-panel-show-code = Pokaż kod pokoju
room-panel-hide-code = Ukryj kod pokoju
room-panel-copy = Kopiuj link
room-panel-copy-code = Kopiuj kod pokoju
room-panel-qr-plain = Pokaż zwykły kod QR
room-panel-qr-soft = Pokaż stylizowany kod QR
room-panel-link-copied = Skopiowano link do pokoju
room-panel-code-copied = Skopiowano kod pokoju
room-panel-watching = { $series }, { $episode }
room-panel-open-episode = Otwórz odcinek
room-panel-people = { $count ->
    [one] 1 osoba
    [few] { $count } osoby
    [many] { $count } osób
   *[other] { $count } osoby
}
room-panel-host = Gospodarz
room-panel-you = Ty
room-panel-ready = Gotowe
room-panel-opening = Otwieranie
room-panel-missing = Nie ma odcinka
room-panel-offset = Twoje przesunięcie
room-panel-offset-earlier = Pół sekundy wcześniej
room-panel-offset-later = Pół sekundy później
room-panel-seconds = { $value } s
room-panel-suggested = Czołówki sugerują { $offset }
room-panel-use-suggested = Użyj
room-panel-leave = Opuść pokój
room-panel-paste = Wklej i dołącz
room-panel-paste-none = Brak kodu pokoju lub linku
room-panel-edit-name = Zmień swoją nazwę
room-panel-leave-question = Jeśli opuścisz pokój i wrócisz, nie będziesz już gospodarzem
room-panel-leave-confirm = Opuść
room-panel-leave-stay = Zostań
room-panel-remove = Usuń z pokoju
room-panel-remove-question = Usunąć { $name }?
room-panel-get-media = Pobierz odcinek
room-panel-downloading = Pobieranie
room-panel-asking = Pytanie gospodarza
room-panel-searching = Szukanie
room-panel-failed = Nie udało się
room-panel-percent = { $percent }%
room-panel-left = zostało { $time }
room-panel-route-swarm = Torrent gospodarza
room-panel-route-sources = Własne źródła
room-panel-route-seed = Seed gospodarza
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }, { $left }
room-panel-peers =
    { $count ->
        [one] { $count } peer, wysyła: { $seeds }
        [few] { $count } peery, wysyła: { $seeds }
        [many] { $count } peerów, wysyła: { $seeds }
       *[other] { $count } peera, wysyła: { $seeds }
    }
room-panel-nothing-picked = Nic jeszcze nie wybrano
room-panel-this-episode = Ten odcinek
room-panel-whole-show = Cały serial
room-panel-next-one = I następny
room-panel-next-three = I trzy następne
room-panel-after-this = I wszystkie po nim
room-panel-more-episodes = Więcej odcinków
room-panel-next-one-later = Następny odcinek
room-panel-next-three-later = Trzy następne
room-panel-after-this-later = Wszystkie po tym
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = Gotowi: { $ready } z { $total }, { $percent }%
room-gate-start = Zacznij mimo to
room-gate-wait = Poczekaj na wszystkich
room-gate-waiting = Czekamy na wszystkich
player-room-speed = Prędkość ustala pokój
player-room-detach = Odłącz od synchronizacji
player-room-resync = Zsynchronizuj
player-room-host-controls = Tylko gospodarz steruje odtwarzaniem. Oglądasz niezależnie, dopóki nie zsynchronizujesz ponownie.
settings-find-room-name =
    .words = wspólne oglądanie razem pokój nazwa znajomi
settings-find-room-relay =
    .words = wspólne oglądanie razem pokój przekaźnik serwer
key-help-key-ctrl-j = Ctrl+J
key-help-room = Wspólne oglądanie
settings-playback-together = Wspólne oglądanie
settings-playback-room-name = Twoja nazwa w pokojach wspólnego oglądania
settings-playback-room-name-placeholder = Twoja nazwa
settings-playback-room-relay = Serwer pokojów

## Pairing (#557)
pair-ask-wants = { $name } chce się sparować
pair-ask-trust = Zaufaj
pair-ask-refuse = Odrzuć
pair-ask-waiting = Czekam na { $name }. Dotknij tam Zaufaj.
pair-ask-paired = Sparowano z { $name }
settings-paired-title = Sparowane urządzenia
settings-paired-none = Jeszcze brak sparowanych urządzeń
settings-paired-since = Sparowano { $date }
settings-paired-unpair = Rozparuj
onboarding-step-devices = Twoje urządzenia
onboarding-title-devices = Oglądaj na telefonie
onboarding-devices-payoff = Cała Twoja biblioteka na telefonie, odtwarzana z tego komputera
onboarding-devices-paired = Sparowano z { $name }
onboarding-devices-share = Udostępniaj moim urządzeniom
onboarding-devices-step-open = Na telefonie otwórz Anibeam i wejdź w Więcej, a potem Komputer.
onboarding-devices-step-pair = Wpisz tam adres tego komputera i dotknij Sparuj.
onboarding-devices-step-trust = Sprawdź, czy oba pokazują ten sam kod, i dotknij Zaufaj na obu.
onboarding-devices-your-phone = Twój telefon
onboarding-ready-devices = Twoje urządzenia
onboarding-ready-devices-as = Sparowano z { $name }.
# Experimental section: profiles (#1785)
settings-section-experimental = Eksperymentalne
settings-about-experimental = Funkcje eksperymentalne
settings-experimental-profiles = Profile
settings-experimental-profile-devices =
    { $count ->
        [0] Brak urządzeń
        [one] { $count } urządzenie
        [few] { $count } urządzenia
        [many] { $count } urządzeń
       *[other] { $count } urządzenia
    }
settings-experimental-profile-no-trackers = Brak serwisów
settings-experimental-owner = Ten komputer należy do
settings-experimental-owner-nobody = Nikogo nie wybrano
settings-find-experimental =
    .words = eksperymentalne profile osoby

usage-bar-legend = { $label } { $value }
