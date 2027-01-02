# pt-BR translation of en/desktop.ftl. An ID missing here is shown in English.

## Nav

nav-home = Início
nav-library = Biblioteca
nav-airing = No ar agora
nav-feed = Feed
nav-watching = Assistindo
nav-stats = Estatísticas
nav-metadata = Info da série
nav-downloads = Downloads
nav-settings = Configurações
nav-series = Série
nav-player = Player
# The control panel of a linked TV (#1977)
nav-cast = Transmissão
nav-show = Série
nav-recommended = Recomendados

## StatusStrip

status-strip-errors = { $count ->
    [one] { $count } erro
   *[other] { $count } erros
}

## ScanSummary

scan-summary-nothing = Nada para mostrar ainda
scan-summary-found = { $count ->
    [one] { $count } série encontrada
   *[other] { $count } séries encontradas
}, { $recognised } reconhecidas
scan-summary-found-need = { $count ->
    [one] { $count } série encontrada
   *[other] { $count } séries encontradas
}, { $recognised } reconhecidas, { $need } precisam de vínculo
scan-summary-episodes = { $count ->
    [one] { $count } episódio
   *[other] { $count } episódios
} no disco.
scan-summary-episodes-watched = { $count ->
    [one] { $count } episódio
   *[other] { $count } episódios
} no disco, { $watched } já assistidos no { $tracker }.
scan-summary-title = Pasta incluída
scan-summary-count-found = encontradas
scan-summary-count-recognised = reconhecidas
scan-summary-count-need = precisam de vínculo
scan-summary-later = Depois
scan-summary-match = Vincular { $count }
scan-summary-open-library = Abrir biblioteca

## UpdateNotice

update-notice-check-failed = O Anibeam não conseguiu verificar atualizações. Confira sua conexão com a internet e tente de novo.
update-notice-up-to-date = O Anibeam está atualizado
update-notice-downloading = Baixando o Anibeam { $version }
update-notice-ready = O Anibeam { $version } está pronto
update-notice-failed = A atualização falhou
update-notice-on-aur = O Anibeam { $version } está no AUR
update-notice-in-repo = O Anibeam { $version } está no repositório { $manager }
update-notice-out = Anibeam { $version } disponível
update-notice-out-titled = Anibeam { $version } “{ $title }” disponível
update-notice-progress = { $percent }%, { $got } de { $total } MB
update-notice-from-source = Esta cópia foi compilada do código: faça pull e recompile
update-notice-no-download = Nenhum download disponível para este computador
update-notice-retry = Repetir
update-notice-update = Atualizar
update-notice-restart = Reiniciar
update-notice-copied = Copiado
update-notice-copy = Copiar
update-notice-release-page = Página da versão
update-notice-later = Depois

## WhatsNew

whats-new-title = Novidades
whats-new-got-it = Entendi
whats-new-github = Lista completa de mudanças no GitHub

## ActivityDrawer

activity-drawer-time-format = HH:mm:ss
activity-drawer-stamp-format = d MMM HH:mm
activity-drawer-stage-library = Biblioteca
activity-drawer-stage-metadata = Metadados
activity-drawer-stage-trackers = Trackers
activity-drawer-stage-franchise = Franquia
activity-drawer-stage-playback = Reprodução
activity-drawer-stage-store = Dados
activity-drawer-stage-system = Sistema
activity-drawer-stage-downloads = Downloads
activity-drawer-level-info = Info
activity-drawer-level-warn = Aviso
activity-drawer-level-error = Erro
activity-drawer-copied-line = Linha copiada
activity-drawer-title = Atividade
activity-drawer-copied = Copiado
activity-drawer-copy = Copiar
activity-drawer-clear-every = Apagar tudo
activity-drawer-copy-tip = Clique para copiar a linha
activity-drawer-fold = Recolher
activity-drawer-empty-technical = Nada registrado ainda.
activity-drawer-empty = Nada para relatar ainda. A atividade do Anibeam vai aparecer aqui.
activity-drawer-watched-one = Episódio { $episode } assistido
activity-drawer-watched-run = Episódios { $first } a { $last } assistidos
activity-drawer-watched-list = Episódios { $list } assistidos
activity-drawer-reached = Assistido até o episódio { $episode }
activity-drawer-moved = Movido para { $list }
activity-drawer-out = Saiu o episódio { $episode }
activity-drawer-yesterday = Ontem
activity-drawer-log = Log

## ActivityColumn

activity-column-episode-run = Episódios { $first } a { $last }
activity-column-episode-list = Episódios { $list }
activity-column-downloads = { $count ->
    [one] { $count } download
   *[other] { $count } downloads
}
activity-column-batch = Download em lote
activity-column-download = Download
activity-column-name-batch = { $title }, um lote
activity-column-name-episode = { $title }, episódio { $number }
activity-column-title = Atividade
activity-column-down = down
activity-column-up = up
activity-column-not-connected = { $client } não está conectado, então o Anibeam não consegue mostrar os downloads dele.
activity-column-connect-again = Reconectar
activity-column-downloading = Baixando agora
activity-column-fewer = Menos
activity-column-more = E mais { $count }
activity-column-nothing-downloading = Nada sendo baixado.
activity-column-finished-today = Concluídos hoje
activity-column-today = Hoje
activity-column-today-empty = Buscas, downloads e novas séries seguidas aparecem aqui conforme acontecem.
activity-column-stopping = Parando
activity-column-starting = Iniciando
activity-column-start-tip = Começar a baixar
activity-column-stop-tip = Parar de baixar; os dados já baixados ficam
activity-column-cancelling = Cancelando
activity-column-cancel-all-tip = Cancelar estes downloads
activity-column-cancel-tip = Cancelar este download
activity-column-size-of = { $got } de { $total }
activity-column-time-format = HH:mm
activity-column-left = faltam { $time }
activity-column-waiting-peers = Esperando peers
activity-column-episodes-done = { $count ->
    [one] { $done } de { $count } episódio pronto
   *[other] { $done } de { $count } episódios prontos
}
activity-column-cube-skipped = Episódio { $number }: pulado
activity-column-cube-done = Episódio { $number }: pronto
activity-column-cube-progress = Episódio { $number }: { $percent }%

## Frame

frame-window-title = { $page } - Anibeam
frame-strip-ready = Pronto
frame-strip-progress = { $doing }, { $done } de { $total }
frame-strip-idle = Nada em andamento
frame-strip-time-format = HH:mm
frame-finish-sign-in = Termine o login no { $tracker } primeiro
frame-did-not-work = Não deu certo.
frame-could-not-open = O Anibeam não conseguiu abrir isso. Copie e abra você mesmo.
frame-copy = Copiar
frame-copied = Copiado
frame-status-refused = O { $tracker } recusou a atualização
frame-status-refused-why = O { $tracker } recusou a atualização: { $why }
frame-lists-refused = Não foi possível mover { $count ->
    [one] 1 série
   *[other] { $count } séries
} para o { $tracker }; veja o log de atividade
frame-lists-moved = { $count ->
    [one] 1 série movida
   *[other] { $count } séries movidas
} para o { $tracker }
frame-notes-refused = O { $tracker } não conseguiu salvar suas notas
frame-notes-refused-why = O { $tracker } não conseguiu salvar suas notas: { $why }
frame-notes-saved = Notas salvas
frame-connected = Conectado ao { $tracker } como { $user }
frame-sign-in-stopped = O login no { $tracker } parou antes de terminar.
frame-toast-hide-details = Ocultar detalhes
frame-toast-details = Detalhes
frame-toast-details-tip = Mostrar o que deu errado, palavra por palavra, e copiar
frame-forward = Avançar
frame-copy-magnet = Copiar magnet
frame-copy-link = Copiar link do torrent
frame-magnet-copied = Magnet copiado
frame-link-copied = Link copiado
frame-open-release-page = Abrir página do release
frame-open-folder = Abrir pasta
frame-copy-path = Copiar caminho
frame-path-copied = Caminho copiado
frame-mark-unwatched = Não assistido a partir daqui
frame-mark-watched = Assistido até aqui
frame-copy-title = Copiar título
frame-open-on-anilist = Abrir no AniList
frame-list-home-online = Mude em cada lista conectada
frame-list-home-unmatched = Guardado neste dispositivo: nenhuma lista tem esta série
frame-list-home-not-carried = Guardado neste dispositivo: sua lista não tem esta série
frame-list-home-offline = Guardado neste dispositivo até você conectar o AniList ou o MyAnimeList
frame-moving-to = Movendo para { $list }
frame-moved-to = Movido para { $list }
frame-plan-added = Incluindo { $title } na sua lista Planejando
frame-plan-listed = { $title } já está na sua lista
frame-delete-watched = { $kind ->
    [film] Excluir filmes assistidos
   *[episode] Excluir episódios assistidos
}
frame-delete-all = { $count ->
    [one] { $kind ->
        [film] Excluir o filme
       *[episode] Excluir o episódio
    }
   *[other] { $kind ->
        [film] Excluir os { $count } filmes
       *[episode] Excluir os { $count } episódios
    }
}
frame-delete-all-unfollow =
    { $count ->
        [one] Excluir e deixar de seguir
       *[other] Excluir tudo e deixar de seguir
    }
frame-series-gone = Essa série não existe mais
frame-delete-none-watched = Nenhum episódio assistido de { $title } no disco
frame-delete-none = Nada de { $title } no disco
frame-delete-files = { $watched ->
    [yes] { $kind ->
        [film] { $count ->
            [one] { $count } filme assistido
           *[other] { $count } filmes assistidos
        }
       *[episode] { $count ->
            [one] { $count } episódio assistido
           *[other] { $count } episódios assistidos
        }
    }
   *[no] { $kind ->
        [film] { $count ->
            [one] { $count } filme
           *[other] { $count } filmes
        }
       *[episode] { $count ->
            [one] { $count } episódio
           *[other] { $count } episódios
        }
    }
}
frame-delete-extras = { $count ->
    [one] { $count } extra
   *[other] { $count } extras
}
frame-delete-and = { $first } e { $second }
frame-join-comma = { $first }, { $second }
frame-delete-heading = Excluir { $what } de { $title }?
frame-delete-base = Os arquivos e as legendas deles vão para a lixeira, então dá para recuperá-los lá. Os torrents serão removidos do cliente de torrent, então podem ser baixados de novo.
frame-delete-confirm = Mover para a lixeira
frame-delete-unfollow-base =
    { $count ->
        [one] A inscrição { $names } também será removida, então novos episódios param de baixar.
       *[other] As inscrições { $names } também serão removidas, então novos episódios param de baixar.
    }
frame-delete-unfollow-confirm = Excluir e deixar de seguir
frame-delete-downloading =
    { $kind ->
        [film] O filme ainda está baixando. Esse download para e o arquivo incompleto é excluído.
       *[episode] { $count ->
                [one] O episódio { $episodes } ainda está baixando. Esse download para e o arquivo incompleto é excluído.
               *[other] Os episódios { $episodes } ainda estão baixando. Esses downloads param e os arquivos incompletos são excluídos.
            }
    }
frame-delete-done = { $what } de { $title } na lixeira
frame-delete-watched-done = { $count ->
    [one] { $count } episódio
   *[other] { $count } episódios
}, { $size }, na lixeira
frame-delete-nothing = Nada para excluir
frame-fix-not-drafted = Corrigido, mas não foi possível rascunhar a issue
frame-fix-agent = Corrigido. { $agent } está analisando, e a issue vai abrir quando terminar
frame-fix-opening = Corrigido. Abrindo a issue
frame-fix-not-saved = Não foi possível salvar a correção: { $error }
frame-fix-undone = { $count ->
    [one] { $count } arquivo lido pelo nome de novo
   *[other] { $count } arquivos lidos pelo nome de novo
}
frame-fix-done = { $count ->
    [one] Corrigida a leitura de { $count } arquivo
   *[other] Corrigida a leitura de { $count } arquivos
}
frame-report-failed = Não foi possível rascunhar a issue: { $error }
frame-report-untriaged = A issue está aberta no seu navegador, sem triagem. { $error }
frame-report-open = A issue está aberta no seu navegador, pronta para enviar
frame-downloads-not-read = Não lido.

## Main.qml
start-failed-title = Sua biblioteca não abriu
start-failed-locked = O Anibeam não tem permissão para gravar na pasta de dados dele. Dê permissão e tente de novo.
start-failed-full = O disco está cheio. Libere um pouco de espaço e tente de novo.
start-failed-unreadable = O { -app-name } não conseguiu ler a biblioteca dele. Tente de novo ou relate a linha abaixo.
start-failed-retry = Tentar de novo
start-failed-quit = Sair
start-failed-copy = Copiar

## HomePage

home-title = Início
home-ago-minutes = há { $count } min
home-ago-hours = há { $count } h
home-ago-days = há { $count } d
home-today = Hoje
home-weekday-format = dddd
home-weekday-short-format = ddd
home-date-format = d MMM
home-day-date-format = ddd, d MMM
home-time-format = HH:mm
home-day-time-format = ddd HH:mm
home-no-date-yet = Sem data ainda
home-unit-hours = h
home-unit-minutes = min
home-tile-season-span = T{ $season } { $span }
home-coming-up-title = Em breve
home-coming-feed = Feed
home-coming-airing = No ar agora
home-recently-aired = Exibidos recentemente
home-recently-aired-when = { $ago }, { $when }
home-recently-aired-meta = { $episode }, { $count } para assistir
home-next-up-at = A seguir, { $time }
home-unit-days-short = d
home-tile-estimated = estimado
home-tile-not-out = não lançado
home-tile-downloading = baixando
home-out-not-downloaded = Ainda não baixado
home-continue = Continuar
home-continue-fact = { $count } séries em andamento
home-on-hold = Em pausa
home-on-hold-fact = { $count } séries para retomar
home-hero-open = Abrir { $title }
home-hero-min-left = faltam { $count } min
home-hero-previous = Série anterior
home-hero-next = Próxima série
home-card-episode = Ep. { $number }
home-card-episode-season = T{ $season } ep. { $number }
home-card-episode-titled = { $episode }, { $title }
home-added = Adicionados recentemente
home-added-fact = { $count } séries adicionadas nas últimas 2 semanas
home-recommended = Recomendados para você
home-recommended-scope = Recomendados de
home-recommended-all = Todos
home-recommended-in-library = Na biblioteca
home-recommended-on-list = Na lista
home-fresh = Comece algo novo
home-fresh-fact = { $count } séries não iniciadas
home-failed-title = O Início não carregou

## Onboarding

onboarding-language = Idioma
onboarding-step-welcome = Boas-vindas
onboarding-step-library = Sua biblioteca
onboarding-step-lists = Sua lista
onboarding-step-downloads = Downloads
onboarding-step-ready = Pronto
onboarding-group-setup = Configuração inicial
onboarding-scan-reading = Lendo a pasta
onboarding-scan-found =
    { $count ->
        [one] { $count } série encontrada
       *[other] { $count } séries encontradas
    }
onboarding-scan-starter-empty = Sua nova pasta está vazia por enquanto
onboarding-scan-no-video = Nenhum arquivo de vídeo encontrado. Confira se você escolheu a pasta certa.
onboarding-scan-your-shows = suas séries
onboarding-scan-looking-up = Buscando { $what }
onboarding-scan-looking-up-tally = Buscando { $what } em segundo plano, { $posters } de { $count } encontradas
onboarding-scan-posters = Baixando pôsteres
onboarding-scan-posters-tally = Baixando pôsteres em segundo plano, { $posters } de { $count } encontrados
onboarding-scan-seasons = Buscando temporadas relacionadas
onboarding-scan-seasons-tally = Buscando temporadas relacionadas em segundo plano, { $posters } de { $count } encontradas
onboarding-choose-folder = Escolha sua pasta de anime
onboarding-step-later = Depois
onboarding-skip-setup = Pular configuração
onboarding-title-welcome = Boas-vindas ao Anibeam
onboarding-title-library = Onde estão seus animes?
onboarding-title-lists = Conecte sua lista de anime
onboarding-title-downloads = Como funcionam os downloads
onboarding-title-ready = Tudo pronto
onboarding-title-later = { $count ->
    [1] Pronto, 1 coisa ficou para depois
    [2] Pronto, 2 coisas ficaram para depois
    [3] Pronto, 3 coisas ficaram para depois
   *[other] Pronto, { $count } coisas ficaram para depois
}
onboarding-body-welcome = O Anibeam guarda seus animes em um só lugar. Ele encontra as séries no seu disco, reproduz aqui mesmo e mantém o AniList ou o MyAnimeList em dia enquanto você assiste.
onboarding-body-library = Escolha a pasta onde você guarda suas séries. Cada subpasta vira uma série com pôster, episódios e progresso. O Anibeam só lê a sua pasta e nunca move nem renomeia arquivos.
onboarding-body-lists = Entre uma vez e cada episódio que você terminar será marcado na sua lista automaticamente. O login acontece no seu navegador, então o Anibeam nunca vê sua senha.
onboarding-body-downloads = Siga uma série na página Downloads e os novos episódios serão baixados para a sua biblioteca conforme vão ao ar. Duas coisas fazem isso funcionar: uma fonte para buscar e um cliente de torrent para baixar.
onboarding-skip-step = Pular por agora
onboarding-get-started = Começar
onboarding-open-app = Abrir o Anibeam
onboarding-continue = Continuar
onboarding-payoff-library = Sua biblioteca
onboarding-payoff-plays = Player embutido
onboarding-payoff-list = Sua lista, sincronizada
onboarding-payoff-episodes = Downloads automáticos
onboarding-films-too = Uma pasta de filmes também funciona: chame-a de Movies.
onboarding-choose-folder-button = Escolher pasta
onboarding-no-folder = Ainda não tenho uma pasta
onboarding-starter-where = Cria uma pasta Anime em { $dir } e a inclui.
onboarding-add-another = Incluir outra pasta
onboarding-shelf-more = mais
onboarding-preview-show = Sua série
onboarding-preview-finished = Episódio 3 terminado aqui
onboarding-preview-on-list = Na sua lista: 3 assistidos
onboarding-search-title = Fontes de download
onboarding-search-tab-rss = Feed de busca RSS
onboarding-search-tab-list = Lista de fontes
onboarding-search-rss-added = { $name } incluído como feed de busca.
onboarding-search-terms-note = Termos: o Anibeam não inclui fontes
onboarding-search-ready = { $count ->
    [one] { $count } fonte pronta para buscar.
   *[other] { $count } fontes prontas para buscar.
}
onboarding-pipe-source = Feed de fontes
onboarding-pipe-client-auto = Cliente embutido
onboarding-pipe-client-existing = Seu qBittorrent
onboarding-pipe-client-none = Só biblioteca local
onboarding-pipe-library = Sua biblioteca
onboarding-fetch-title = Cliente de torrent
onboarding-fetch-auto = Deixar com o Anibeam
onboarding-fetch-recommended = Recomendado
onboarding-fetch-existing = Já uso o qBittorrent
onboarding-fetch-none = Tenho meus próprios arquivos
onboarding-ready-library = Biblioteca
onboarding-ready-library-series = { $count ->
    [one] { $count } pasta
   *[other] { $count } pastas
}, { $series } séries até agora
onboarding-ready-library-empty = { $count ->
    [one] { $count } pasta
   *[other] { $count } pastas
}, vazia por enquanto
onboarding-ready-library-scanning = { $count ->
    [one] { $count } pasta
   *[other] { $count } pastas
}, verificando
onboarding-ready-lists = Sua lista
onboarding-ready-lists-as = { $tracker }, como { $user }
onboarding-ready-downloads = Downloads
onboarding-ready-downloads-sources = { $sources ->
    [0] Nenhuma fonte ainda
    [one] { $sources } fonte
   *[other] { $sources } fontes
}
onboarding-ready-downloads-opens = As configurações de downloads abrem em seguida
onboarding-ready-set-up = Configurar agora

## Rail.qml

rail-home = Início
rail-library = Biblioteca
rail-airing = No ar
rail-downloads = Downloads
rail-settings = Configurações
rail-downloads-complete =
    { $count ->
        [one] Downloads: { $count } série seguida está completa
       *[other] Downloads: { $count } séries seguidas estão completas
    }
rail-settings-note = Configurações: { $note }

## FixSheet.qml

fix-kind-episode = Episódio
fix-kind-opening = Abertura
fix-kind-ending = Encerramento
fix-kind-preview = Prévia
fix-kind-special = Especial
fix-kind-other = Outro
fix-reads-season-episode = Temporada { $season } episódio { $number }
fix-reads-extra = { $kind } { $index }
fix-apply-not-started = { -app-name } não conseguiu iniciar as correções. Toque em Aplicar para tentar de novo.
fix-title = Corrigir a leitura dos arquivos
fix-rescan = Verificar pasta de novo
fix-rescan-started = Lendo a pasta de novo
fix-filled-in = Preenchido
fix-fill-in = Preencher
fix-column-file = Arquivo
fix-column-reads-as = Lido como
fix-column-should-be = Deveria ser
fix-fixed = Corrigido
fix-number-placeholder = Nº
fix-index-placeholder = Nenhum
fix-keep = Manter a correção
fix-leave-as-read = Deixar este arquivo como foi lido
fix-read-by-name = Ler este arquivo pelo nome de novo
fix-report = Abrir uma issue pública no GitHub
fix-close-unapplied =
    { $count ->
        [one] Fechar sem aplicar { $count } correção?
       *[other] Fechar sem aplicar { $count } correções?
    }
fix-number-invalid = Corrija primeiro o número em vermelho
fix-close-anyway = Fechar assim mesmo
fix-keep-editing = Continuar editando
fix-apply-count =
    { $count ->
        [one] Aplicar { $count } correção
       *[other] Aplicar { $count } correções
    }

## MatchPanel.qml

match-matched-to = Vinculada a { $title }
match-applied = Vínculo aplicado
match-found-tvmaze = Série encontrada no TVmaze
match-found-tmdb = Encontrado no TMDB
match-found-anilist = Encontrada no AniList
match-found-anilist-season = Encontrada no AniList, temporada { $season }
match-found-mal = Encontrada no MyAnimeList
match-sites-and = { $first } e { $next }
match-matched-on = Vinculada em { $sites }
match-provider-silent = { $provider } não respondeu
match-title-walk = Vínculo, { $walk }
match-title = Vínculo
match-skip = Pular
match-refresh-info = Atualizar info
match-refreshing = Atualizando { $title }
match-clear-confirm = Remover: apaga o link e a contagem de episódios definida
match-clear = Remover vínculo
match-cleared = Vínculo removido
match-search-placeholder = Buscar no { $provider }
match-link-tvmaze = Cole um link do TVmaze ou do IMDb
match-link-tmdb = Cole um link do TMDB ou do IMDb
match-link-anilist = Cole um link do AniList ou do MyAnimeList
match-look-up = Buscar
match-searching = Buscando no { $provider }
match-type-more = Digite pelo menos duas letras para buscar no { $provider }.
match-no-results = Nenhum título encontrado no { $provider }.
watching-on-disk = No disco
watching-on-anilist = No AniList
watching-not-in-library = Fora da biblioteca
watching-anilist-updated = AniList atualizado { $when }
watching-airing = No ar
watching-next-in = Próximo: { $title } em { $wait }
watching-episodes-waiting = Episódios esperando
watching-up-to-date = Em dia
watching-anilist-only = Só no AniList
watching-summary-waiting =
    { $count ->
        [one] { $count } série tem episódios esperando.
       *[other] { $count } séries têm episódios esperando.
    }
watching-caught-up = Tudo em dia.
watching-start-watching = Começar a assistir
watching-play-next = Assistir próximo
watching-open-on-anilist = Abrir no AniList
watching-refreshing = Atualizando
watching-connect-title = O AniList não está conectado
watching-connect-waiting = Esperando o navegador
watching-connect-anilist = Conectar AniList
watching-load-failed-title = A lista Assistindo não carregou
watching-planning-failed-title = A lista Planejando não carregou
watching-empty-title = Nada na sua lista Assistindo
watching-open-anilist = Abrir o AniList
watching-planning-on-disk = { $count } no disco

## LibraryPage.qml

library-hidden =
    { $count ->
        [one] { $count } série ocultada
       *[other] { $count } séries ocultadas
    }
library-hidden-sync-stops =
    { $count ->
        [one] { $count } série ocultada, e a sincronização dela está pausada
       *[other] { $count } séries ocultadas, e a sincronização delas está pausada
    }
library-unhidden =
    { $count ->
        [one] { $count } série de volta, sincronizando de novo
       *[other] { $count } séries de volta, sincronizando de novo
    }
library-undo = Desfazer
library-clearing-score =
    { $count ->
        [one] Apagando a nota de { $count } série
       *[other] Apagando a nota de { $count } séries
    }
library-rating =
    { $count ->
        [one] Dando nota { $score } a { $count } série
       *[other] Dando nota { $score } a { $count } séries
    }
library-moving =
    { $count ->
        [one] Movendo { $count } série para { $list }
       *[other] Movendo { $count } séries para { $list }
    }
library-rescanning =
    { $count ->
        [one] Verificando { $count } série de novo
       *[other] Verificando { $count } séries de novo
    }
library-finding-matches =
    { $count ->
        [one] Buscando vínculo para { $count } série
       *[other] Buscando vínculo para { $count } séries
    }
library-sort-last-viewed = Vistos recentemente
library-sort-downloaded = Baixados recentemente
library-sort-title = Título
library-sort-progress = Progresso
library-sort-average-score = Nota média
library-sort-my-score = Minha nota
library-dir-a-to-z = A a Z
library-dir-z-to-a = Z a A
library-dir-oldest = Mais antigos
library-dir-newest = Mais novos
library-dir-least-watched = Menos assistidos
library-dir-most-watched = Mais assistidos
library-dir-lowest = Menor primeiro
library-dir-highest = Maior primeiro
library-group-none = Nada
library-group-season = Temporada
library-group-type = Tipo
library-group-genre = Gênero
library-group-watch-state = Status
library-empty-none = Sua biblioteca está vazia
library-empty-scanning = { $count ->
    [1] Procurando vídeos na sua pasta
   *[other] Procurando vídeos nas suas pastas
}
library-empty-nothing = { $count ->
    [1] Ainda não há vídeos nesta pasta
   *[other] Ainda não há vídeos nestas pastas
}
library-empty-missing = { $count ->
    [1] Esta pasta não está lá
   *[other] Estas pastas não estão lá
}
library-empty-guide = Primeiros passos
library-empty-add-folder = Incluir pasta
library-empty-get = Achar algo para ver
library-empty-airing = Explorar no ar
library-empty-scan-again = Verificar de novo
library-empty-settings = Config. da biblioteca
library-empty-pick-folder = Escolha uma pasta para a biblioteca
library-tab-all = Tudo
library-tab-series = Séries
library-tab-movies = Filmes
library-tab-watched = Assistidos
library-tab-hidden = Ocultos
library-tab-on-my-list = Na minha lista
library-tab-health = Saúde da biblioteca
library-tab-stats = Estatísticas
library-tab-fix-matches = Corrigir correspondências
library-count-movies =
    { $count ->
        [one] { $count } filme
       *[other] { $count } filmes
    }
library-count-watched = { $count } assistidos
library-count-hidden = { $count } ocultos
library-count-series =
    { $count ->
        [one] { $count } série
       *[other] { $count } séries
    }
library-title = Biblioteca
library-all-genres = Todos os gêneros
library-all-library = Toda a biblioteca
library-search-placeholder = Buscar títulos ou pastas
library-sort = Ordenar
library-group = Agrupar
library-display = Exibição
library-grid-style = Estilo da grade
library-grid-compact = Compacto
library-grid-comfortable = Confortável
library-franchises-together = Franquias juntas
library-watched-shows = Séries assistidas
library-franchise-releases =
    { $count ->
        [one] { $count } lançamento
       *[other] { $count } lançamentos
    }
library-franchise-meta = Franquia
library-load-failed-title = A biblioteca não carregou
library-no-matches = Nada encontrado para "{ $query }"
library-none-in-genre =
    { $what ->
        [series] Nenhuma série de { $genre } aqui
        [films] Nenhum filme de { $genre } aqui
        [watched] Nenhuma série assistida de { $genre } aqui
        [hidden] Nenhuma série oculta de { $genre } aqui
       *[shows] Nenhuma série de { $genre } aqui
    }
library-none-here =
    { $what ->
        [series] Nenhuma série aqui
        [films] Nenhum filme aqui
        [watched] Nenhuma série assistida aqui
        [hidden] Nenhuma série oculta aqui
       *[shows] Nenhuma série aqui
    }
library-clear-search = Limpar busca
library-show-all = Mostrar tudo
library-picked = { $count } selecionados
library-pick-all = Todos
library-pick-all-tip = Selecionar todos os cards visíveis (Ctrl+A)
library-unhide = Mostrar
library-hide = Ocultar
library-rate = Avaliar
library-rate-tip = Aplicar uma nota a cada série selecionada em todos os trackers conectados
library-needs-tracker = Precisa de um tracker conectado e de uma série vinculada
library-move-to-list = Mover para lista
library-rescan = Verificar de novo
library-find-match = Buscar vínculo
library-find-match-tip = Buscar um vínculo para cada seleção sem vínculo
library-all-matched = Todas as séries selecionadas já têm vínculo

## MetadataPage.qml

metadata-title = Info da série
metadata-filter-all = Tudo { $count }
metadata-filter-series = Séries { $count }
metadata-filter-films = Filmes { $count }
metadata-filter-missing = Registradas antes { $count }
metadata-scan-started = Verificação iniciada
metadata-sort-added = Incluídos
metadata-sort-season = Temporada
metadata-sort-a-to-z = A a Z
metadata-section-unmatched = Não reconhecidas
metadata-section-missing = Registradas antes
metadata-section-incomplete = Episódios faltando
metadata-section-empty = Não baixadas
metadata-section-airing = No ar
metadata-section-complete = Completas
metadata-no-info = Sem info da série ainda
metadata-state-aired = { $have } de { $aired } exibidos
metadata-state-of = { $have } de { $expected }
metadata-state-of-extra = { $have } de { $expected } +{ $extra }
metadata-detail-none-aired = Nenhum dos { $aired } episódios exibidos está no disco
metadata-detail-aired = { $have } de { $aired } exibidos no disco

metadata-detail-aired-missing = { $have } de { $aired } exibidos no disco, { $missing } faltando
metadata-detail-none = Nenhum dos { $expected } episódios está no disco
metadata-detail-missing = { $have } de { $expected } no disco, { $missing } faltando
metadata-walk-position = { $at } de { $total }
metadata-walk-done = Essa foi a última
metadata-walk-left =
    { $count ->
        [one] Falta { $count } em Não reconhecidas
       *[other] Faltam { $count } em Não reconhecidas
    }
metadata-next-in = Próximo em { $wait }
metadata-files-of = { $have } de { $expected }
metadata-files-on-disk = Arquivos no disco
metadata-forgot = { $title } removida
metadata-refreshed-failed = { $refreshed } atualizadas, { $failed } não puderam ser atualizadas
metadata-refreshed =
    { $count ->
        [one] { $count } série atualizada
       *[other] { $count } séries atualizadas
    }
metadata-found =
    { $count ->
        [one] { $count } série encontrada
       *[other] { $count } séries encontradas
    }
metadata-found-some-left =
    { $count ->
        [one] { $count } série encontrada, { $unmatched } ainda não reconhecidas
       *[other] { $count } séries encontradas, { $unmatched } ainda não reconhecidas
    }
metadata-found-nothing = Nada novo encontrado, { $unmatched } ainda não reconhecidas
metadata-all-recognised = Todas as séries foram reconhecidas
metadata-count =
    { $count ->
        [one] { $count } série
       *[other] { $count } séries
    }
metadata-search-placeholder = Filtrar títulos
metadata-find-rest = Buscar o resto
metadata-find-rest-started = Buscando as pastas que o Anibeam ainda não conhece
metadata-find-rest-tip = Busca cada pasta sem vínculo nos sites de metadados, na ordem definida nas Configurações
metadata-refresh-all = Atualizar tudo
metadata-refresh-all-started = Atualizando a info de todas as séries
metadata-refresh-all-tip = Baixa de novo os metadados de cada série reconhecida
metadata-crawling = Buscando ligações da franquia
metadata-crawl-progress = { $done } de { $total }
metadata-load-failed-title = A info das séries não carregou
metadata-empty-scanned-title = Nada encontrado nas suas pastas ainda
metadata-no-matches = Nada encontrado para "{ $query }"
metadata-nothing-under =
    { $filter ->
        [Series] Nada em Séries
        [Movies] Nada em Filmes
        [MissingFiles] Nada em Sumidos
       *[other] Nada em { $filter }
    }
metadata-scan-all = Verificar tudo
metadata-add-folder = Incluir pasta
metadata-clear-search = Limpar busca
metadata-show-all = Mostrar tudo
metadata-refreshing = Atualizando { $title }
metadata-refresh-tip = Baixar de novo a info desta série
metadata-forget-armed = Remover
metadata-forget-confirm-tip = Clique de novo para remover esta série e o histórico dela do Anibeam
metadata-forget-tip = A pasta não está mais no disco: remover esta série e o histórico dela do Anibeam

## AiringPage.qml

airing-title = No ar agora
airing-sort-popular = Popularidade
airing-sort-score = Nota
airing-sort-trending = Em alta
airing-sort-favourites = Favoritos
airing-sort-soonest = Próximo episódio
airing-sort-aired = Episódios exibidos
airing-sort-episodes = Nº de episódios
airing-sort-start = Data de estreia
airing-sort-duration = Duração do episódio
airing-sort-title = Título
airing-dir-most-popular = Mais populares
airing-dir-least-popular = Menos populares
airing-dir-lowest = Menor primeiro
airing-dir-highest = Maior primeiro
airing-dir-least-trending = Menos em alta
airing-dir-most-trending = Mais em alta
airing-dir-fewest = Menos primeiro
airing-dir-most = Mais primeiro
airing-dir-soonest = Mais próximos
airing-dir-latest = Mais tardios
airing-dir-oldest = Mais antigos
airing-dir-newest = Mais novos
airing-dir-shortest = Mais curtos
airing-dir-longest = Mais longos
airing-dir-a-to-z = A a Z
airing-dir-z-to-a = Z a A
airing-season =
    { $season ->
        [Winter] Inverno { $year }
        [Spring] Primavera { $year }
        [Summer] Verão { $year }
        [Fall] Outono { $year }
       *[other] { $season } { $year }
    }
airing-ago-minutes = há { $minutes } min
airing-ago-hours = há { $hours } h
airing-ago-days = há { $days } d
airing-episode-out = { $episode } lançado { $ago }
airing-no-date = Sem data ainda
airing-in-library = Na biblioteca
airing-out-today =
    { $count ->
        [one] { $count } episódio lançado hoje
       *[other] { $count } episódios lançados hoje
    }
airing-dismissed-one = { $title } não aparece mais aqui
airing-dismissed =
    { $count ->
        [one] { $count } série não aparece mais aqui
       *[other] { $count } séries não aparecem mais aqui
    }
airing-planned-already-one = { $title } já está na sua lista
airing-planned-already-all = Todas já estão na sua lista
airing-planned =
    { $count ->
        [one] Incluindo { $count } série na sua lista Planejando
       *[other] Incluindo { $count } séries na sua lista Planejando
    }
airing-planned-some-already =
    { $count ->
        [one] Incluindo { $count } série na sua lista Planejando ({ $already } já estavam nela)
       *[other] Incluindo { $count } séries na sua lista Planejando ({ $already } já estavam nela)
    }
airing-play-next = Assistir próximo
airing-plan-to-watch = Quero assistir
airing-get-more-episodes = Baixar mais episódios
airing-get-episodes = Baixar episódios
airing-open-on-anilist = Abrir no AniList
airing-not-interested = Sem interesse
airing-not-interested-count = { $count } sem interesse
airing-not-interested-tip = Séries que você marcou como sem interesse, nas Configurações
airing-refreshing = Atualizando
airing-pick-season = Escolher outra temporada
airing-filter-all = Tudo
airing-filter-lists = Nas minhas listas
airing-filter-library = Na minha biblioteca
airing-hide-lists = Ocultar minhas listas
airing-hide-lists-tip = Deixar de fora as séries das suas listas no AniList ou no MAL
airing-hide-library = Ocultar minha biblioteca
airing-hide-library-tip = Deixar de fora as séries de que você tem episódios
airing-out-now = Já saiu
airing-out-last-day =
    { $count ->
        [one] { $count } episódio nas últimas 24 horas
       *[other] { $count } episódios nas últimas 24 horas
    }
airing-out-fewer = Menos
airing-out-all = Todos os { $count }
airing-sort = Ordenar
airing-load-failed-title = Não foi possível acessar o AniList
airing-reading-title = Carregando séries no ar
airing-nothing-now = Nada no ar agora
airing-nothing-for = Nada no ar em { $season }
airing-nothing-read = Nada carregado ainda
airing-hides-empty-title = Seus filtros ocultam tudo aqui
airing-lists-empty-title = Nada aqui está nas suas listas
airing-library-empty-title = Nada aqui está na sua biblioteca
airing-show-everything = Mostrar tudo
airing-picked = { $count } selecionadas
airing-undo = Desfazer
airing-season-name =
    { $season ->
        [Winter] Inverno
        [Spring] Primavera
        [Summer] Verão
        [Fall] Outono
       *[other] { $season }
    }

## EpisodeRow.qml

episode-row-date-time-format = ddd, d MMM, HH:mm
episode-row-date-upcoming-format = ddd, d MMM
episode-row-date-format = d MMM yyyy
episode-row-mark-unwatched-tip = { $state }. Clique para marcar como não assistido a partir daqui
episode-row-mark-watched-tip = { $state }. Clique para marcar como assistido até aqui
episode-row-next-up = A seguir
episode-row-versions =
    { $count ->
        [one] { $count } versão
       *[other] { $count } versões
    }
episode-row-versions-tip =
    { $count ->
        [one] O mesmo episódio de { $count } release. Clique para escolher qual toca
       *[other] O mesmo episódio de { $count } releases. Clique para escolher qual toca
    }
episode-row-downloading = Baixando { $percent }%
episode-row-get = Baixar episódio
episode-row-predicted = Previsto
episode-row-extra = Extra
episode-row-resume = Retomar em { $time }

## EpisodeCubes.qml

episode-cubes-one = Um episódio
episode-cubes-range =
    { $count ->
        [one] { $count } episódio, { $first } a { $last }
       *[other] { $count } episódios, { $first } a { $last }
    }
episode-cubes-tip = Episódio { $number }: { $state }

## EpisodesPane.qml

episodes-pane-extras =
    { $count ->
        [one] { $count } extra
       *[other] { $count } extras
    }
episodes-pane-unmatched =
    { $count ->
        [one] { $count } arquivo sem vínculo
       *[other] { $count } arquivos sem vínculo
    }
episodes-pane-on-disk = No disco
episodes-pane-not-on-disk = Fora do disco
episodes-pane-season = T{ $season }
episodes-pane-get-tip = Baixar episódio { $number }
episodes-pane-none-on-disk = Nenhum episódio no disco
episodes-pane-get-episodes = Baixar episódios
episodes-pane-change-match = Mudar vínculo
episodes-pane-refreshing = Atualizando { $title }

## ShowDetail.qml

show-detail-not-in-library = Esta pasta ainda não está na biblioteca. Quando uma verificação a encontrar, o pôster e os episódios aparecem aqui.
show-detail-film-on-disk = O filme está no disco.
show-detail-film-not-on-disk = O filme ainda não está no disco.
show-detail-complete-line = A exibição terminou, e todos os { $total } episódios estão aqui. Não vem mais nada, então seguir a série não tem mais o que fazer.
show-detail-finished = Exibição concluída.
show-detail-airing = No ar.
show-detail-have-of-total = { $have } de { $total } episódios aqui.
show-detail-have =
    { $count ->
        [one] { $count } episódio aqui.
       *[other] { $count } episódios aqui.
    }
show-detail-next-predicted =
    { $count ->
        [one] { $span } está previsto em { $wait }.
       *[other] { $span } estão previstos em { $wait }.
    }
show-detail-next-airs =
    { $count ->
        [one] { $span } vai ao ar em { $wait }.
       *[other] { $span } vão ao ar em { $wait }.
    }
show-detail-missing =
    { $count ->
        [one] O episódio { $list } não está aqui.
       *[other] Os episódios { $list } não estão aqui.
    }
show-detail-missing-more = Os episódios { $list } e mais { $more } não estão aqui.
show-detail-downloaded = Baixado
show-detail-downloading = Baixando { $percent }%
show-detail-taken-adding = Pego pela regra, incluindo
show-detail-taken = Pego pela regra
show-detail-left-out = Deixado de fora pela regra
show-detail-subscribed-reading = Seguindo. O qBittorrent está lendo o feed.
show-detail-taken-moving = A regra pega { $taken } { $releases ->
        [one] do { $releases } release
       *[other] dos { $releases } releases
    } do feed; { $moving ->
        [one] { $moving } está
       *[other] { $moving } estão
    } baixando abaixo.
show-detail-taken-held = A regra pega { $taken } { $releases ->
        [one] do { $releases } release
       *[other] dos { $releases } releases
    } do feed; { $torrents ->
        [one] { $torrents } torrent está
       *[other] { $torrents } torrents estão
    } no cliente.
show-detail-taken-adding-line = A regra pega { $taken } { $releases ->
        [one] do { $releases } release
       *[other] dos { $releases } releases
    } do feed; o qBittorrent está { $taken ->
        [one] incluindo-o.
       *[other] incluindo-os.
    }
show-detail-feed-holds-nothing = O feed ainda não tem releases. Os releases correspondentes vão baixar automaticamente assim que aparecerem.
show-detail-nothing-fits = Nada no feed corresponde à regra ainda. Os releases correspondentes vão baixar automaticamente assim que aparecerem.
show-detail-complete = Completa
show-detail-open-in-library = Abrir na biblioteca
show-detail-feed-finds-nothing = Este feed não encontra nada
show-detail-feed-empty-query = Ele busca “{ $query }” em { $source }, que não retornou resultados, então nada novo pode corresponder à regra. Uma busca mais curta costuma retornar resultados; as palavras retiradas podem ficar na regra.
show-detail-feed-empty = Ele busca em { $source }, que não retornou resultados, então nada novo pode corresponder à regra. Uma busca mais curta costuma retornar resultados; as palavras retiradas podem ficar na regra.
show-detail-feed-empty-earlier = O qBittorrent ainda mostra o que uma versão anterior deste feed encontrou.
show-detail-repairing = Consertando
show-detail-repair = Consertar
show-detail-unsubscribe = Deixar de seguir
show-detail-remove-torrents =
    { $count ->
        [one] Remover o torrent
       *[other] Remover { $count } torrents
    }
show-detail-searches = Busca
show-detail-quoted = “{ $words }”
show-detail-whole-feed = o feed inteiro
show-detail-from = De
show-detail-rule = Regra
show-detail-rule-unfollowable = Não baixa novos episódios: a fonte responde a buscas mas não tem feed
show-detail-rule-active = Ativa
show-detail-keeps = Mantém
show-detail-keeps-value = releases com “{ $words }”
show-detail-drops = Descarta
show-detail-drops-value = releases com { $words }
show-detail-or = { $first } ou { $second }
show-detail-last-took = Último pego
show-detail-saves-to = Salva em
show-detail-folder = Pasta
show-detail-in-the-feed = No feed
show-detail-feed-reading = Lendo o feed.
show-detail-feed-is-empty = O feed está vazio.
show-detail-read-again = Ler de novo
show-detail-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeders
    }
show-detail-download = Baixar
show-detail-torrents = Torrents
show-detail-torrents-waiting = Esperando o qBittorrent incluir o que a regra pega.
show-detail-torrents-none = Nenhum torrent no cliente para esta pasta.
show-detail-episode-code = T{ $season }E{ $number }
show-detail-source-host = { $source } ({ $host })

## SeriesPage.qml

series-trackers-both = { $first } e { $second }
series-count-cleared = Contagem de episódios apagada
series-count-set = Definida para { $count } episódios
series-held-one-undated = Episódio { $first } ainda sem data
series-held-range-undated = Episódios { $first } a { $last } ainda sem data
series-held-one-due = Episódio { $first } previsto em { $when }
series-held-range-due = Episódios { $first } a { $last } previstos em { $when }
series-held-month-format = MMMM 'de' yyyy
series-fix-schedule = Episódios e datas
series-fix-files = Arquivos
series-fix-rescan-folder = Verificar pasta de novo
series-fix-match = Vínculo
series-find-match = Buscar vínculo
series-rescan-show = Verificar série de novo
series-open-in-show-info = Abrir em Info da série
series-delete-done =
    { $kind ->
        [film] { $count ->
            [one] { $count } filme movido para a lixeira
           *[other] { $count } filmes movidos para a lixeira
        }
        [episode] { $count ->
            [one] { $count } episódio movido para a lixeira
           *[other] { $count } episódios movidos para a lixeira
        }
       *[file] { $count ->
            [one] { $count } arquivo movido para a lixeira
           *[other] { $count } arquivos movidos para a lixeira
        }
    }
# $device is the other computer's name
series-delete-done-on =
    { $kind ->
        [film] { $count ->
            [one] { $count } filme movido para a lixeira em { $device }
           *[other] { $count } filmes movidos para a lixeira em { $device }
        }
        [episode] { $count ->
            [one] { $count } episódio movido para a lixeira em { $device }
           *[other] { $count } episódios movidos para a lixeira em { $device }
        }
       *[file] { $count ->
            [one] { $count } arquivo movido para a lixeira em { $device }
           *[other] { $count } arquivos movidos para a lixeira em { $device }
        }
    }
series-delete-picked =
    { $kind ->
        [film] { $count ->
            [one] { $count } filme selecionado.
           *[other] { $count } filmes selecionados.
        }
        [episode] { $count ->
            [one] { $count } episódio selecionado.
           *[other] { $count } episódios selecionados.
        }
       *[file] { $count ->
            [one] { $count } arquivo selecionado.
           *[other] { $count } arquivos selecionados.
        }
    }

series-delete-move-picked =
    { $kind ->
        [film] { $count ->
            [one] Mover { $count } filme para a lixeira
           *[other] Mover { $count } filmes para a lixeira
        }
        [episode] { $count ->
            [one] Mover { $count } episódio para a lixeira
           *[other] Mover { $count } episódios para a lixeira
        }
       *[file] { $count ->
            [one] Mover { $count } arquivo para a lixeira
           *[other] Mover { $count } arquivos para a lixeira
        }
    }
series-delete-move-picked-on =
    { $kind ->
        [film] { $count ->
            [one] Mover { $count } filme para a lixeira em { $device }
           *[other] Mover { $count } filmes para a lixeira em { $device }
        }
        [episode] { $count ->
            [one] Mover { $count } episódio para a lixeira em { $device }
           *[other] Mover { $count } episódios para a lixeira em { $device }
        }
       *[file] { $count ->
            [one] Mover { $count } arquivo para a lixeira em { $device }
           *[other] Mover { $count } arquivos para a lixeira em { $device }
        }
    }
series-delete-click = Clique nos arquivos para excluir.
series-delete-move = Mover para a lixeira
series-delete-move-on = Mover para a lixeira em { $device }
series-pick-none = Nenhum
series-pick-all = Todos
series-rescan-started = Verificação iniciada
series-rated = Nota { $score }
series-rated-cleared = Nota apagada
series-score-not-saved = Não foi possível salvar a nota.
series-still-downloading-plays = { $episode } ainda está baixando. Ele vai tocar quando o download terminar.
series-open-downloads = Abrir Downloads
series-format-series = Série
series-tracker-refused = O { $tracker } recusou a atualização
series-tracker-refused-why = O { $tracker } recusou a atualização: { $why }
series-tracker-check-accounts = { $list }. Verifique a conexão em Configurações > Contas.
series-watched-up-to = Assistido até { $episode }
series-unwatched-from = Não assistido a partir de { $episode }
series-undo = Desfazer
series-play-downloading = Baixando episódio { $number }
series-play-downloading-unnumbered = Baixando episódio
series-play-continue = Continuar
series-play-again = Assistir de novo
series-play-continue-episode = Continuar episódio { $number }
series-play-next-season = Continuar para a próxima temporada
series-play-again-from = Rever do episódio { $number }
series-play-episode = Assistir episódio { $number }
series-stop-rewatching = Parar de reassistir
series-page-not-tracked = Não registrada
series-not-tracked-on-disk =
    { $count ->
        [one] Não registrada, { $count } episódio no disco
       *[other] Não registrada, { $count } episódios no disco
    }
series-watched = { $count } assistidos
series-watched-of = { $watched } de { $total } assistidos
series-watched-of-estimate = { $watched } de { $total }+ assistidos
series-facts-episodes-estimate =
    { $count ->
        [one] { $count } episódio+
       *[other] { $count } episódios+
    }
series-facts-each = { $runtime } cada
series-facts-on-disk = { $count } no disco
series-facts-details = Detalhes
series-facts-hide-details = Ocultar detalhes
series-next = Próximo: { $episode }
series-episodes-downloading =
    { $count ->
        [one] { $count } episódio baixando
       *[other] { $count } episódios baixando
    }
series-all-watched = Tudo assistido
series-no-poster = Sem pôster
series-next-season-span = T{ $season } { $span }
series-next-predicted = { $span } previsto para { $date }, em { $wait }
series-next-date-format = ddd, d MMM
series-next-airs =
    { $count ->
        [one] { $span } vai ao ar em { $wait }
       *[other] { $span } vão ao ar em { $wait }
    }
series-downloading-episodes =
    { $count ->
        [one] Baixando { $count } episódio
       *[other] Baixando { $count } episódios
    }
series-downloading-film = Baixando
series-count-season-ends = A temporada { $season } termina no episódio { $number }
series-count-ends = Termina no episódio { $number }
series-count-gave-way = Você definiu { $count } episódios, o que não vale mais
series-count-set-by-you = { $line }, definido por você
series-change = Mudar
series-get-episodes = Baixar episódios
series-your-score = Sua nota { $score }
series-rate = Avaliar
series-page-average-score = Nota média { $score }
series-page-imdb = IMDb { $score }
series-page-imdb-votes = { $votes } votos
series-page-mal = MyAnimeList { $score }
series-add-to-list = Incluir em uma lista
series-page-rewatched =
    { $count ->
        [one] Reassistido { $count } vez
       *[other] Reassistido { $count } vezes
    }
series-your-notes = Suas notas
series-studio = Estúdio
series-open-anilist = Abrir no AniList
series-open-mal = Abrir no MyAnimeList
series-add-notes = Incluir notas
series-unhide = Mostrar
series-show-title-text = Mostrar o título como texto
series-show-logo = Mostrar o logo
series-hide = Ocultar
series-hidden-toast = { $title } está oculta aqui, e o Anibeam para de sincronizá-la com o AniList e o MyAnimeList
series-unhidden-toast = { $title } voltou e sincroniza de novo
series-quick-fix = Correção rápida
series-film = Filme
series-film-watched = Assistido
series-film-not-started = Ainda não assistido
series-film-mark-watched = Marcar como assistido
series-film-mark-unwatched = Marcar como não assistido
series-episodes = Episódios
series-extras = Aberturas, encerramentos e mais
series-extras-openings = Aberturas
series-extras-endings = Encerramentos
series-extras-previews = Prévias e trailers
series-extras-specials = Especiais
series-extras-other = Outros
series-extras-group = { $kind }, { $count }
series-extra-files = Arquivos a mais
series-synopsis = Sinopse
series-other-titles = Outros títulos
series-less = Menos
series-more = Mais
series-match = Vínculo
series-naming-title = Nomes que funcionam
series-fix-how-files-read = Corrigir a leitura dos arquivos
series-characters = Personagens
series-related-filling = Ainda carregando do AniList.
series-stills-hide = Ocultar miniaturas
series-stills-show = Mostrar miniaturas
series-tab-seasons = Temporadas e relacionados
series-seasons = Temporadas
series-relations = Relacionados
series-seasons-here = Você está aqui
series-relations-joins = Conectado a { $title }
series-seasons-none = Sem temporadas ou relacionados no AniList
series-tags = Tags
series-hide-spoilers = Ocultar spoilers
series-spoilers = Spoilers
series-all-tags = Todas as tags
series-tag = { $name }, { $rank }%
series-recommendations = Recomendações
series-relation-owned = Na sua biblioteca
series-relation-unreleased = Ainda não lançado
series-relation-on-anilist = No AniList
series-score-saved = Nota salva
series-score-cleared = Nota apagada

## GetShow.qml

get-show-the-client = o cliente de torrent
get-show-group-batch = lote de { $group }
get-show-run = { $first } a { $last }
get-show-episodes =
    { $count ->
        [one] Episódio { $list }
       *[other] Episódios { $list }
    }
get-show-episodes-inline =
    { $count ->
        [one] episódio { $list }
       *[other] episódios { $list }
    }
get-show-sending-to = Enviando para { $client }
get-show-go =
    { $count ->
        [one] Baixar { $count } episódio
       *[other] Baixar { $count } episódios
    }
get-show-go-replace =
    { $count ->
        [one] Baixar { $count } episódio e substituir
       *[other] Baixar { $count } episódios e substituir
    }
get-show-go-subscribe =
    { $count ->
        [one] Baixar { $count } episódio e seguir
       *[other] Baixar { $count } episódios e seguir
    }
get-show-go-replace-subscribe =
    { $count ->
        [one] Baixar { $count } episódio, substituir e seguir
       *[other] Baixar { $count } episódios, substituir e seguir
    }
get-show-subscribe = Seguir para novos episódios
get-show-nothing-new = Nada novo para baixar
get-show-pick-episode = Escolha um episódio
get-show-replace-off = Desativado. Os arquivos selecionados para { $episodes } são pulados porque já estão na sua biblioteca. Ative para substituí-los.
get-show-replace-on = Os arquivos atuais de { $episodes } vão para a lixeira quando os novos downloads terminarem.
get-show-replace-on-the-way =
    { $count ->
        [one] { $episodes } está baixando agora: esse download será cancelado e os arquivos parciais irão para a lixeira.
       *[other] { $episodes } estão baixando agora: esses downloads serão cancelados e os arquivos parciais irão para a lixeira.
    }
get-show-kind-on-demand = Inicia quando uma busca precisa
get-show-kind-rss-search = Busca RSS
get-show-kind-rss-feed = Feed RSS
get-show-kind-json-search = Busca JSON
get-show-kind-indexer-search = Busca em indexador
get-show-ready = Pronta
get-show-running = Rodando
get-show-not-running = Parada
get-show-switched-off = Desativada
get-show-show-releases = Ver releases
get-show-show-releases-on = Ver releases em { $name }
get-show-try-again = Tentar de novo
get-show-searching = Buscando
get-show-searching-source = Buscando em { $name }
get-show-searching-elapsed = { $label }, { $seconds } s
get-show-releases =
    { $count ->
        [one] { $count } release
       *[other] { $count } releases
    }
get-show-releases-covered =
    { $count ->
        [one] { $count } release, { $cover } de { $total } episódios cobertos
       *[other] { $count } releases, { $cover } de { $total } episódios cobertos
    }
get-show-on-your-list = Na sua lista
get-show-plan-to-watch = Quero assistir
get-show-on-your-list-tip = Está na sua lista
get-show-plan-to-watch-tip = Colocar na sua lista Planejando
get-show-open-series-tip = A página da série: detalhes, episódios e reprodução
get-show-about = Sobre a série
get-show-about-tip = A página da série: história, títulos relacionados e trailer
get-show-next-in = Episódio { $number } em { $wait }
get-show-airing = No ar
get-show-finished = Concluída
get-show-total-episodes = { $count } episódios
get-show-downloading-episodes =
    { $count ->
        [one] Baixando { $count } episódio
       *[other] Baixando { $count } episódios
    }
get-show-downloading-torrents =
    { $count ->
        [one] Baixando { $count } torrent
       *[other] Baixando { $count } torrents
    }
get-show-in-library = Na sua biblioteca
get-show-not-in-library = Fora da sua biblioteca
get-show-downloading = Baixando
get-show-stop-all = Parar tudo
get-show-start-all = Iniciar tudo
get-show-stop-all-tip = Parar todos os downloads desta série; o que já veio fica
get-show-start-all-tip = Retomar todos os downloads desta série
get-show-cancel-all = Cancelar tudo
get-show-cancel-all-tip = Cancelar todos os downloads desta série e mover o que gravaram para a lixeira
get-show-sources = Fontes disponíveis
get-show-check-again = Verificar de novo
get-show-check-again-tip = Pergunta a cada provedor sob demanda se ele está rodando. Não inicia nada.
get-show-search-source = Buscar em { $name }
get-show-release-list = Todos os releases em lista
get-show-your-library = Sua biblioteca
get-show-library-on-disk = { $have } de { $total } no disco
get-show-library-downloading = { $count } baixando
get-show-library-nothing = Nada ainda
get-show-row-batch = { $group }, lote
get-show-batch-unlisted = episódios não listados, a série inteira pelo título, um torrent
get-show-nothing-new-picked = Nada novo selecionado
get-show-nothing-picked = Nada selecionado
get-show-pick-provider = Escolha um provedor
get-show-plan-line = { $episodes } de { $groups } em { $source }.
get-show-and = { $first } e { $second }
get-show-not-on-host = Não está em { $device }
get-show-host-has =
    { $count ->
        [one] { $device } já tem { $episodes }.
       *[other] { $device } já tem { $episodes }.
    }
get-show-library-has =
    { $count ->
        [one] Sua biblioteca já tem { $episodes }.
       *[other] Sua biblioteca já tem { $episodes }.
    }
get-show-together = no total
get-show-torrents-unit =
    { $count ->
        [one] torrent
       *[other] torrents
    }
get-show-replace = Substituir episódios que você já tem
get-show-sequential = Baixar em ordem
get-show-sequential-on = Ativado: cada novo torrent baixa as partes do início, então os primeiros episódios terminam primeiro e você pode assistir enquanto o resto baixa. Um pouco mais lento no total.
get-show-sequential-off = Desativado: o cliente baixa as partes na ordem que o swarm oferece.
get-show-rolling = Downloads contínuos
get-show-rolling-on = Ativado: { $count } episódios vão baixar agora, e terminar um inicia o próximo.
get-show-rolling-on-delete = Ativado: { $count } episódios vão baixar agora, e terminar um inicia o próximo. Os episódios assistidos são excluídos automaticamente.
get-show-rolling-off = Desativado: todos os episódios selecionados baixam de uma vez.
get-show-follow-off = Desativado: novos episódios aparecem aqui como faltas, e nada baixa automaticamente.
get-show-follow-no-feed = { $source } não tem feed para seguir, então novos episódios não podem baixar automaticamente dela.
get-show-follow-pick-group = Escolha um grupo primeiro: seguir acompanha um grupo e uma qualidade.
get-show-follow-batch-only = { $group } só tem um lote aqui, então não há feed de episódios avulsos para seguir.
get-show-follow-on = Ativado: um feed para { $feed } em { $source }. Novos episódios baixam automaticamente assim que aparecem.
get-show-confirm =
    { $count ->
        [one] { $episodes } está baixando agora. Substituí-lo vai cancelar esse download e mover os arquivos parciais para a lixeira.
       *[other] { $episodes } estão baixando agora. Substituí-los vai cancelar esses downloads e mover os arquivos parciais para a lixeira.
    }
get-show-confirm-go = Cancelar e substituir
get-show-state-error = Erro
get-show-state-files-missing = Arquivos faltando
get-show-state-stopped = Parado
get-show-state-waiting-peers = Esperando peers
get-show-state-metadata = Baixando metadados
get-show-state-queued = Na fila
get-show-state-checking = Verificando arquivos
get-show-state-allocating = Alocando
get-show-state-moving = Movendo arquivos
get-show-state-waiting = Esperando
get-show-a-batch = Um lote
get-show-no-group = Grupo fora do nome
get-show-likely = provavelmente { $source }
get-show-tracker = tracker { $tracker }
get-show-not-known = Ainda não se sabe
get-show-bytes-of = { $done } de { $size }
get-show-speed-down = { $speed }/s down
get-show-time-left = faltam { $wait }
get-show-stopping = Parando
get-show-starting = Iniciando
get-show-stop = Parar
get-show-start-tip = Voltar a baixar
get-show-stop-tip = Parar de baixar; os dados já baixados ficam
get-show-cancelling = Cancelando
get-show-cancel-tip = Cancelar este download e mover o que ele gravou para a lixeira
get-show-episode-order = Baixar na ordem dos episódios
get-show-episode-order-on = Ativado: as partes vêm do início de cada arquivo, então os primeiros episódios terminam primeiro.
get-show-cube-skipped = Episódio { $number }: pulado
get-show-cube-done = Episódio { $number }: pronto
get-show-cube-percent = Episódio { $number }: { $percent }%
get-show-fact-torrent = Torrent
get-show-fact-release = Release
get-show-fact-from = De
get-show-fact-saving-to = Salvando em
get-show-span-counting = Contando
get-show-span-unknown = { $runs }?
get-show-span-episodes = Episódios { $runs }
get-show-cube-no-release = Episódio { $number }: nenhum release de { $group }
get-show-seeders = { $count } seeders
get-show-cube-on-disk = já no disco, clique para substituir
get-show-cube-downloading = baixando agora, clique para substituir
get-show-extra-complete-series = Série completa
get-show-extra-multi-season = Várias temporadas
get-show-extra-ova = OVA
get-show-extra-ovas = OVAs
get-show-extra-specials = Especiais
get-show-extra-movie = Filme
get-show-extra-movies = Filmes
get-show-extra-extras = Extras
get-show-extra-ep = Ep. { $runs }
get-show-extra-badge-count = +{ $count }
get-show-extra-badge-more = +mais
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
get-show-extra-episodes-more = { $episodes } + mais
get-show-batch-counting-short = contando…
get-show-plan-also = Também neste torrent
get-show-plan-different-show = Outra série
get-show-plan-whole-torrent = torrent inteiro
get-show-plan-videos-unit =
    { $count ->
        [one] vídeo
       *[other] vídeos
    }
get-show-plan-other-summary = Este torrent é de { $other }, não de { $show }.
get-show-plan-other-fallback = esta série
get-show-plan-complete-with = Série completa com { $items }.
get-show-plan-complete-only = Pacote da série completa.
get-show-plan-includes = Inclui { $items }.
get-show-plan-items = { $items }.
get-show-plan-extra-beyond =
    { $count ->
        [one] { $count } vídeo extra além destes episódios.
       *[other] { $count } vídeos extra além destes episódios.
    }
get-show-go-other = Baixar { $title }
get-show-go-other-batch = Baixar lote de { $title }
get-show-go-more-count = { $base } + { $count } mais
get-show-go-more = { $base } + mais

## TorrentRow

torrent-row-state-downloading = Baixando
torrent-row-state-stalled = Travado
torrent-row-state-metadata = Baixando metadados
torrent-row-state-queued = Na fila
torrent-row-state-stopped = Parado
torrent-row-state-done = Pronto
torrent-row-state-seeding = Semeando
torrent-row-state-checking = Verificando
torrent-row-state-moving = Movendo
torrent-row-state-error = Erro
torrent-row-state-files-missing = Arquivos faltando
torrent-row-state-making-room = Liberando espaço
torrent-row-state-finding-peers = Procurando peers
torrent-row-state-waiting = Esperando
torrent-row-done-of-size = { $done } de { $size }
torrent-row-speed-down = { $speed }/s down
torrent-row-speed-up = { $speed }/s up
torrent-row-time-left = faltam { $time }
torrent-row-seeders =
    { $count ->
        [one] { $count } seeder
       *[other] { $count } seeders
    }
torrent-row-rolling = contínuo, episódios { $next } a { $through } de { $total }
torrent-row-stop = Parar
torrent-row-seed = Semear

## SourceRow

source-row-counts = { $count } séries
source-row-counts-movies =
    { $movies ->
        [one] { $count } séries, { $movies } pasta de filmes
       *[other] { $count } séries, { $movies } pastas de filmes
    }
source-row-unavailable = Indisponível
    .tip = O Anibeam não consegue acessar esta pasta. Se ela está num disco desconectado ou não montado, conecte-o e o Anibeam a pega de novo. Se ela mudou de lugar, remova-a aqui e inclua o novo local.
source-row-rescan = Verificar de novo
source-row-remove-question = Remover { $name }, { $count } séries e o histórico delas?

## StartSourceSheet

start-source-title = Iniciar { $service } para { $name }?
start-source-busy = Iniciando { $service }. { $name } é ativada quando ele responder; isso pode levar até um minuto.
start-source-body = { $service } é o serviço que busca em { $name } para o Anibeam. Iniciá-lo o roda em segundo plano neste computador, e ele continua rodando depois que o Anibeam fecha.
start-source-starting = Iniciando

## SearchProgress

search-progress-why-slow = { $endpoint } está lento para responder agora.
search-progress-searching = Buscando
search-progress-seconds = { $seconds } s
search-progress-try = Tentar { $endpoint }

## ReleaseTable

release-table-col-release = Release
release-table-col-group = Grupo
release-table-col-res = Res
release-table-col-rip = Rip
release-table-col-ep = Ep
release-table-col-size = Tamanho
release-table-col-seeders = Seeders
release-table-col-leechers = Leechers
release-table-col-downloads = Downloads
release-table-col-released = Lançado
release-table-tick-all = Selecionar todos os releases
release-table-untick-all = Desmarcar todos os releases
release-table-on-disk = No disco
release-table-other-on-disk = Outro release no disco
release-table-season-batch = Lote da temporada { $season }
release-table-batch = Lote
release-table-via = via { $source }
release-table-season-episode = T{ $season } { $episode }
release-table-episode-range = { $first }-{ $last }
release-table-date-format = d 'de' MMMM 'de' yyyy, HH:mm
release-table-download = Baixar
release-table-more = e mais { $count }. Filtre a lista ou ordene para ver outros primeiro.
release-table-pick = Escolher este release

## DownloadsPage

downloads-title = Downloads
downloads-builtin-client = Cliente embutido
downloads-start-done = { $name } está rodando e ativada
downloads-disk-film = Filme
downloads-disk-watched = { $size } assistidos
downloads-disk-all-watched = tudo assistido
downloads-delete-watched-menu =
    { $count ->
        [one] Todos os episódios assistidos: { $count } episódio, { $size }
       *[other] Todos os episódios assistidos: { $count } episódios, { $size }
    }
downloads-delete-finished-menu =
    { $count ->
        [one] Todas as séries concluídas que você assistiu: { $count } série, { $size }
       *[other] Todas as séries concluídas que você assistiu: { $count } séries, { $size }
    }
downloads-titles-and = { $list } e { $last }
downloads-titles-more = { $list } e mais { $count }
downloads-delete-finished-none = Nenhuma série concluída foi assistida por completo
downloads-delete-watched-none = Nada assistido está no disco
downloads-delete-finished-heading =
    { $count ->
        [one] Excluir { $count } série concluída, { $size }?
       *[other] Excluir { $count } séries concluídas, { $size }?
    }
downloads-delete-finished-base = { $titles }. Inclui só séries marcadas como concluídas com todos os episódios assistidos; séries no ar ou sem confirmação ficam. Todos os arquivos delas (inclusive extras) vão para a lixeira, e os torrents serão removidos do { $client }, então podem ser baixados de novo.
downloads-delete-watched-heading =
    { $count ->
        [one] Excluir { $count } episódio assistido, { $size }?
       *[other] Excluir { $count } episódios assistidos, { $size }?
    }
downloads-delete-watched-base = Todos os episódios que você assistiu, em todas as séries. Episódios não assistidos e extras ficam. Os arquivos e as legendas vão para a lixeira, então dá para recuperá-los. Os torrents serão removidos do { $client }, então podem ser baixados de novo.
downloads-move-to-trash = Mover para a lixeira
downloads-remove-group-torrents =
    { $count ->
        [one] Remover o torrent
       *[other] Remover os { $count } torrents
    }
downloads-run-span = { $from } a { $to }
downloads-run-pair = { $first } e { $second }
downloads-gap-missing =
    { $count ->
        [one] Episódio { $runs } faltando
       *[other] Episódios { $runs } faltando
    }
downloads-gap-not-downloaded =
    { $count ->
        [one] Episódio { $runs } não baixado
       *[other] Episódios { $runs } não baixados
    }
downloads-gap-then-not-downloaded = { $runs } não baixados
downloads-trying-query = Tentando { $query }
downloads-client-settings = Config. do cliente de torrent
downloads-error-unknown = Algo deu errado. Tente de novo.
downloads-search-all-off = Todas as fontes estão desativadas. Ative uma para buscar.
downloads-turn-on = Ativar { $name }
downloads-search-no-sources = Ainda não há fontes de busca. Inclua uma lista de fontes em Configurações > Downloads.
downloads-no-sources = Ainda não há fontes para buscar
downloads-search-none-started = Nenhuma fonte conseguiu iniciar a busca. Tente de novo em instantes.
downloads-auto-resolution = Filtrado para { $resolution }, a mais alta disponível
downloads-search-one-failed = A busca em { $name } não funcionou. Tente de novo, ou busque em outra fonte.
downloads-search-all-failed = Nenhuma fonte conseguiu buscar. Tente de novo em instantes.
downloads-narrowing-on = Filtrando em { $name }
downloads-refine-zero = Isso não deixaria nada, então a lista fica como está.
downloads-refine-no-match = Nenhum release tem esse termo.
downloads-refine-empty = Digite um termo para filtrar.
downloads-refine-no-change = Isso não mudaria nada.
downloads-movie-tick-one = Selecione um release e clique em Baixar como filme.
downloads-group-downloading = Baixando
downloads-group-seeding = Semeando
downloads-group-done = Prontos
downloads-group-stopped = Parados
downloads-group-broken = Arquivos faltando
downloads-sub-nofeed = Não dá para seguir
downloads-sub-complete = Completas
downloads-sub-airing = No ar
downloads-sub-incomplete = Incompletas
downloads-sub-missing = Fora da biblioteca
downloads-torrents =
    { $count ->
        [one] { $count } torrent
       *[other] { $count } torrents
    }
downloads-rule-film-on-disk = Filme, no disco
downloads-rule-all-here = Todos os { $total } aqui
downloads-rule-next =
    { $predicted ->
        [yes] Ep { $episode } previsto em { $time }
       *[no] Ep { $episode } em { $time }
    }
downloads-rule-next-span =
    { $predicted ->
        [yes] Ep { $episode } a { $through } previstos em { $time }
       *[no] Ep { $episode } a { $through } em { $time }
    }
downloads-rule-have-of = { $have } de { $total } aqui
downloads-rule-have =
    { $count ->
        [one] { $count } episódio aqui
       *[other] { $count } episódios aqui
    }
downloads-tag-not-downloaded = Não baixado
downloads-tag-missing = { $count } faltando
downloads-tag-n-not-downloaded = { $count } não baixados
downloads-tag-unknown = Desconhecido
downloads-speed-down = { $speed }/s down
downloads-time-left = faltam { $time }
downloads-repair-trying = Tentando buscas mais curtas
downloads-sent-to-client = { $title } enviado para o { $client }
downloads-sent-to-client-adding = { $title } enviado para { $client }. Ainda está sendo adicionado.
downloads-files-torrents = o que os torrents baixaram
downloads-files-torrents-remote = o que os torrents baixaram, excluído pelo { $client }
downloads-files-folder-and = { $folder } e { $torrents }
downloads-unsubscribe-heading = Deixar de seguir { $title }?
downloads-followed-times = Seguida { $count } vezes
downloads-keep-one = Manter uma
downloads-keep-heading = Manter uma inscrição para { $title }
downloads-keep-confirm =
    { $count ->
        [one] Remover a outra
       *[other] Remover as outras { $count }
    }
downloads-unsubscribe-base = O feed e a regra de download serão removidos do { $client }, então nenhum episódio novo será baixado.
downloads-unsubscribe-complete-heading = Deixar de seguir as { $count } séries completas?
downloads-unsubscribe-complete-base = Os feeds e as regras de download delas serão removidos do { $client }. Todos os episódios delas já estão na sua biblioteca.
downloads-files-folders-and-torrents = as pastas delas e o que os torrents baixaram
downloads-subscription-stays = { $base } Você continua seguindo a série.
downloads-cancel-heading = Cancelar { $title }?
downloads-cancel-group-base =
    { $count ->
        [one] O download vai parar e ser removido do { $client }.
       *[other] Os { $count } downloads vão parar e ser removidos do { $client }.
    }
downloads-files-so-far-it = o que ele baixou até agora
downloads-files-so-far-they = o que eles baixaram até agora
downloads-cancel-download = Cancelar o download
downloads-keep-downloading = Continuar baixando
downloads-remove-heading = Remover { $title }?
downloads-remove-group-base =
    { $count ->
        [one] O torrent será removido do { $client }; os arquivos ficam, a não ser que você marque a caixa abaixo.
       *[other] Os { $count } torrents serão removidos do { $client }; os arquivos ficam, a não ser que você marque a caixa abaixo.
    }
downloads-remove-detail-base =
    { $count ->
        [one] O { $count } torrent será removido do { $client }; os arquivos ficam, a não ser que você marque a caixa abaixo.
       *[other] Os { $count } torrents serão removidos do { $client }; os arquivos ficam, a não ser que você marque a caixa abaixo.
    }
downloads-remove-broken-heading = Remover os torrents das { $count } séries com arquivos faltando?
downloads-remove-broken-base = Os { $count } torrents serão removidos do { $client }. As pastas deles não existem, então nenhum arquivo será tocado; as séries seguidas continuam.
downloads-remove-torrent-heading = Remover este torrent?
downloads-files-it-downloaded = o que ele baixou
downloads-cancel-torrent-heading = Cancelar este download?
downloads-cancel-many-heading =
    { $count ->
        [one] Cancelar { $count } download?
       *[other] Cancelar { $count } downloads?
    }
downloads-cancel-many-base = Todos os downloads desta série vão parar e ser removidos do { $client }.
downloads-cancel-many-finished = { $base } Os concluídos ({ $count }) também serão removidos do { $client }, e os arquivos deles ficam.
downloads-cancel-all = Cancelar todos
downloads-summary-connecting = Conectando.
downloads-summary-client-on = { $client } { $version } está conectado.
downloads-summary-client-off = { $client } não está conectado. Confira o endereço e a senha em Configurações > Downloads.
downloads-summary-native = O próprio Anibeam busca nas suas fontes.
downloads-summary-native-with = O próprio Anibeam busca nas suas fontes. { $client }
downloads-subscribed-as = Seguindo como { $name }.
downloads-asked-to-subscribe = Pedido enviado para { $client } seguir { $name }. Ainda está sendo configurado.
downloads-repaired =
    { $count ->
        [one] { $name } consertada: o feed encontra { $count } release
       *[other] { $name } consertada: o feed encontra { $count } releases
    }
downloads-repaired-keeps =
    { $count ->
        [one] { $name } consertada: o feed encontra { $count } release e a regra mantém “{ $term }”
       *[other] { $name } consertada: o feed encontra { $count } releases e a regra mantém “{ $term }”
    }
downloads-sent-torrents =
    { $count ->
        [one] { $count } torrent enviado para o { $client }.
       *[other] { $count } torrents enviados para o { $client }.
    }
downloads-sent-torrents-adding =
    { $count ->
        [one] { $count } torrent enviado para { $client }. Ainda está sendo adicionado.
       *[other] { $count } torrents enviados para { $client }. Ainda estão sendo adicionados.
    }
downloads-added-torrents =
    { $count ->
        [one] { $count } torrent incluído.
       *[other] { $count } torrents incluídos.
    }
downloads-trashed-paths =
    { $count ->
        [one] { $count } caminho de { $title } movido para a lixeira
       *[other] { $count } caminhos de { $title } movidos para a lixeira
    }
downloads-show-gone = Essa série não está mais na biblioteca
downloads-activity-hide = Ocultar atividade
downloads-activity = Atividade
downloads-moving =
    { $count ->
        [one] { $count } download ativo
       *[other] { $count } downloads ativos
    }
downloads-back = Voltar para Downloads
downloads-chip-search-ready = Busca pronta
downloads-chip-search-starting = Busca iniciando
downloads-chip-search-off = Busca desativada
downloads-chip-client-on = { $client } { $version }
downloads-chip-client-off = { $client } desligado
downloads-chip-client-not-connected = { $client } não está conectado. Reconecte, ou confira o endereço nas Configurações
downloads-chip-client-switch = Clique para trocar de cliente
downloads-connecting = Conectando
downloads-reconnect = Reconectar
downloads-search-placeholder = Busque uma série ou um nome de release
downloads-search-go-tip = Buscar nomes de release em { $names }
downloads-search-go-off = Todas as fontes estão desativadas.
downloads-suggest-airing =
    { $predicted ->
        [yes] No ar, episódio { $episode } previsto em { $time }
       *[no] No ar, episódio { $episode } em { $time }
    }
downloads-suggest-airing-span =
    { $predicted ->
        [yes] No ar, episódios { $episode } a { $through } previstos em { $time }
       *[no] No ar, episódios { $episode } a { $through } em { $time }
    }
downloads-suggest-finished = Concluída
downloads-suggest-in-library = Na sua biblioteca
downloads-suggest-on-anilist = No AniList, fora da sua biblioteca
downloads-plan-to-watch = Quero assistir
downloads-suggest-release-search = Buscar nomes de release com “{ $query }” em { $names }
downloads-key-return = Enter
downloads-magnet-invalid = Este link magnet não aponta para nenhum torrent
downloads-magnet-film = Baixar como filme
downloads-sources = Fontes
downloads-source-hint-starting = iniciando
downloads-source-hint-down = parada
downloads-source-with-state = { $name }: { $state }
downloads-source-tip-down = { $name } precisa de um serviço ajudante que não está rodando. Clique para iniciá-lo.
downloads-source-tip-on = As buscas perguntam a { $name }. Clique para desativar.
downloads-source-tip-off = Desativada. Clique para perguntar a { $name } de novo.
downloads-source-tip-url = { $tip } { $url }
downloads-check = Verificar
    .tip = Pergunta se cada fonte sob demanda está rodando. Não inicia nada.
downloads-check-busy = Verificando
downloads-back-to-grid = Voltar à grade
    .tip = Voltar a { $title } e ao que cada provedor encontrou. Esc faz o mesmo.
downloads-releases-on =
    { $count ->
        [one] { $count } release em { $name }
       *[other] { $count } releases em { $name }
    }
downloads-found-searching = buscando
downloads-found-failed = falhou
downloads-found-cancelled = cancelada
downloads-found-retry-tip =
    { $why }
    Clique para tentar de novo
downloads-facet-groups = Grupo do release
downloads-facet-quality = Qualidade
downloads-facet-words = Palavras
downloads-filters-fewer = Menos filtros
downloads-filters-more = Mais filtros ({ $count })
downloads-narrow-placeholder = Filtre por um termo, ou -termo para excluir
downloads-best-match = Melhor opção
    .tip = Mantém os releases que se parecem com o melhor: { $query }
downloads-best-match-none = Nenhum release se destaca aqui
downloads-strip-have-of = { $have } de { $total } episódios no disco
downloads-strip-have =
    { $count ->
        [one] { $count } episódio no disco
       *[other] { $count } episódios no disco
    }
downloads-strip-next =
    { $predicted ->
        [yes] episódio { $episode } previsto em { $time }
       *[no] episódio { $episode } em { $time }
    }
downloads-strip-next-span =
    { $predicted ->
        [yes] episódios { $episode } a { $through } previstos em { $time }
       *[no] episódios { $episode } a { $through } em { $time }
    }
downloads-strip-complete = completa
downloads-strip-line-more = { $disk }, { $more }.
downloads-sentence = { $text }.
downloads-strip-none-on-disk = Nenhum destes releases é de um episódio que você já tem.
downloads-strip-on-disk =
    { $count ->
        [one] { $count } release aqui é o arquivo que você tem, marcado No disco
       *[other] { $count } releases aqui são os arquivos que você tem, marcados No disco
    }
downloads-strip-other-on-disk =
    { $count ->
        [one] { $count } release é de um episódio que você tem de outro release
       *[other] { $count } releases são de episódios que você tem de outro release
    }
downloads-strip-both = { $first }; { $second }.
downloads-tick-missing =
    { $count ->
        [one] Selecionar o { $count } episódio que falta
       *[other] Selecionar os { $count } episódios que faltam
    }
    .tip = Para cada episódio que falta, seleciona o release com mais seeders
downloads-open-in-library = Abrir na biblioteca
downloads-not-this-show = Não é esta série
downloads-no-releases = Nenhum release
downloads-try-source = Tentar { $name }
downloads-ticked =
    { $count ->
        [one] { $count } release selecionado
       *[other] { $count } releases selecionados
    }
downloads-nothing-ticked = Nada selecionado
downloads-ticked-size = { $size } no total.
downloads-tick-all = Selecionar todos
downloads-working = Trabalhando
downloads-download-ticked =
    { $count ->
        [one] Baixar { $count } release
       *[other] Baixar { $count } releases
    }
downloads-download-shown = Baixar os { $count } mostrados
downloads-download-all = Baixar todos os { $count }
downloads-download-movie = Baixar como filme
    .tip = Um release selecionado, salvo direto na pasta de filmes
downloads-subscribe = Seguir
downloads-name-placeholder = Tirado do primeiro release
downloads-subscribe-search = Seguir esta busca
downloads-subscribe-no-feed = Não há feed para seguir aqui
downloads-preview-again = Mostrar a regra de novo
downloads-preview-show = Mostrar a regra que ela cria
downloads-preview-from = De { $host }
downloads-preview-from-named = De { $host } ({ $name })
downloads-preview-must = Precisa conter { $terms }
downloads-preview-must-not = Não pode conter { $terms }
downloads-lens-gaps-count = Faltas na biblioteca  { $count }
downloads-lens-airing-count = No ar  { $count }
downloads-lens-following-count = Seguindo  { $count }
downloads-lens-downloaded-count = Baixados  { $count }
downloads-nothing-missing = Nada faltando
downloads-need-files =
    { $count ->
        [one] { $count } download está sem arquivos
       *[other] { $count } downloads estão sem arquivos
    }
downloads-need-errors =
    { $count ->
        [one] { $count } download parou por causa de um erro
       *[other] { $count } downloads pararam por causa de um erro
    }
downloads-need-show = Mostrar
downloads-lens-airing-none = Nada na sua biblioteca está no ar
downloads-airing-now = No ar agora
downloads-lens-following = Seguindo
downloads-card-next =
    { $predicted ->
        [yes] Episódio { $episode } previsto em { $time }
       *[no] Episódio { $episode } em { $time }
    }
downloads-card-next-span =
    { $predicted ->
        [yes] Episódios { $episode } a { $through } previstos em { $time }
       *[no] Episódios { $episode } a { $through } em { $time }
    }
downloads-rules-error = O Anibeam não conseguiu ler as séries seguidas. Tente de novo em instantes.
downloads-removing-to-go = Removendo, faltam { $count }
downloads-unsubscribe-all = Deixar de seguir as { $count }
downloads-unsubscribe = Deixar de seguir
downloads-no-rules = Nenhuma série seguida
downloads-search = Buscar
downloads-usage-watched = Assistidos
downloads-usage-not-watched = Não assistidos
downloads-deleting = Excluindo
downloads-delete-watched = Excluir assistidos
downloads-delete-watched-frees = Excluir { $size } assistidos
downloads-remove-all = Remover os { $count }
downloads-on-disk = No disco
downloads-nothing-downloaded = Nada baixado
downloads-client-off-title = { $client } não está conectado
downloads-connect-again = Reconectar
downloads-view-grid = Grade
downloads-view-list = Lista
downloads-chip-subscribed = Seguindo
downloads-speed-up = { $speed }/s up
downloads-broken-some = { $count } com arquivos faltando
downloads-tag-watched = Assistido

## PlayerDelays.qml

player-delays-title = Atraso
player-delays-subtitles = Legendas
player-delays-audio = Áudio
player-delays-subtitles-earlier = Legendas 0,1 s antes
player-delays-subtitles-later = Legendas 0,1 s depois
player-delays-audio-earlier = Áudio 0,1 s antes
player-delays-audio-later = Áudio 0,1 s depois
player-delays-reset = Zerar até o próximo arquivo
player-delays-none = Sem atraso

## TrackPicker.qml

track-picker-off = Desativado

## RollControls.qml

roll-controls-window = Mantendo { $ahead } prontos: episódios { $next } a { $through } de { $total }
roll-controls-window-watched = Mantendo { $ahead } prontos: episódios { $next } a { $through } de { $total }, { $watched } assistidos
roll-controls-more = Baixar mais { $count }
roll-controls-more-tip = Baixar os próximos episódios agora. Os downloads contínuos voltam quando você alcançar.
roll-controls-fewer-tip = Manter um a menos à frente
roll-controls-ahead = { $count } à frente
roll-controls-further-tip = Manter um a mais à frente
roll-controls-all = Baixar tudo
roll-controls-all-tip = Parar de manter só alguns prontos e baixar todos os episódios que faltam
roll-controls-all-question = Baixar os { $count } episódios que faltam?

## PlayerChrome.qml

player-chrome-delays = Atraso de legenda e áudio
player-chrome-audio = Faixa de áudio
player-chrome-subtitles = Legendas
player-chrome-subtitles-off = Legendas desativadas
player-chrome-casting-to = Transmitindo para { $device }
player-chrome-cast = Transmitir para TV
player-chrome-mark-watched = Marcar como assistido
player-chrome-shortcuts = Atalhos de teclado
player-chrome-fullscreen = Tela cheia
player-chrome-exit-fullscreen = Sair da tela cheia
player-chrome-stay = Ficar
player-chrome-skip-intro = Pular abertura
player-chrome-skip-outro = Pular créditos
player-chrome-playing-on = Reproduzindo em { $device }
player-chrome-replay = Repetir

## CastPage.qml

# Tip of the control panel's button that goes back 10 seconds on the TV
cast-back-10 = Voltar 10 segundos
# Tip of the control panel's button that goes forward 10 seconds on the TV
cast-forward-10 = Avançar 10 segundos
# Once casting stopped: goes on in this window from where the TV was
cast-play-here = Reproduzir aqui

## PlayerPage.qml

player-title = Player
player-next = Próximo
player-next-season = Próxima temporada
player-extra-no-next = Um extra não tem próximo episódio
player-last-episode = Este é o último episódio
player-extra-no-previous = Um extra não tem episódio anterior
player-first-episode = Este é o primeiro episódio
player-resumed-at = Retomado em { $time }
player-start-over = Recomeçar
player-audio-track = Áudio: { $track }
player-subtitles-track = Legendas: { $track }
player-subtitles-on = Legendas: ativadas
player-subtitles-off = Legendas desativadas
player-no-subtitles = Este arquivo não tem legendas
player-delay-seconds = { $value } s
player-audio-delay = Atraso do áudio { $value }
player-subtitle-delay = Atraso da legenda { $value }
player-volume = Volume { $volume }
player-speed = Velocidade { $speed }×
player-hold-fast = 2× enquanto segura
player-no-chapters = Este arquivo não tem capítulos
player-last-chapter = Este é o último capítulo
player-chapter = Capítulo { $number }
player-chapter-titled = Capítulo { $number }: { $title }
player-screenshot-saved = Salvo em Imagens/Anibeam
player-skipped-intro = Abertura pulada
player-skipped-outro = Créditos pulados
player-undo = Desfazer
player-not-tracked-because = Não registrado: { $reason }.
player-outcome-said = { $tracker }: { $words }
player-outcome-failed = Não foi possível atualizar { $tracker }
player-outcome-ok = { $tracker }: ok
player-outcome-at = { $tracker } em { $progress }
player-outcome-tracked = Registrado
player-outcome-not-tracked = Não registrado
player-outcome-could-not-update = Não foi possível atualizar sua lista
player-outcome-tracked-list = Registrado: { $list }
player-outcome-not-tracked-list = Não registrado: { $list }
player-outcome-failed-list = Não foi possível atualizar sua lista: { $list }
player-rated = Nota { $score }
player-score-failed = Não foi possível salvar a nota
player-would-not-play = Este episódio não quis tocar. O arquivo pode estar danificado ou ter sumido.
player-get-it-again = Baixar de novo
player-frame = Quadro { $number } em { $time }
player-audio-title = Áudio
player-subtitles-title = Legendas
player-cast-to = Transmitir para
player-cast-looking = Procurando Chromecasts e TVs
player-cast-unreachable = Não foi possível acessar a TV
player-cast-tv = TV
player-cast-stop = Parar de transmitir para { $device }
player-cast-connecting = Conectando
player-cast-loading = Carregando
player-cast-playing = Reproduzindo
player-cast-paused = Pausado
player-cast-finished = Terminado
player-cast-stopped = Parado
player-cast-device = { $device }, { $kind }
player-rate-prompt = O último episódio foi registrado. Avaliar esta série?
player-rate = Avaliar
player-not-now = Agora não
player-rewatching = Reassistindo à série?

## EndpointReposPanel.qml

endpoint-repos-panel-title = Listas de fontes
endpoint-repos-panel-could-not-start = O Anibeam não conseguiu iniciar isso. Tente de novo em instantes.
endpoint-repos-panel-needs-value = { $name } precisa de um valor
endpoint-repos-panel-values-of = Valores de { $name }
endpoint-repos-panel-asks-again = { $name } versão { $version } pede de novo
endpoint-repos-panel-needs-fields = Precisa de { $fields } antes de buscar.
endpoint-repos-panel-no-longer-offered = Não é mais oferecida pela lista de fontes.
endpoint-repos-panel-update-requests-to = A atualização envia requisições para { $host }.
endpoint-repos-panel-unreadable = Não foi possível ler esta lista de fontes. Clique em Atualizar listas para tentar de novo.
endpoint-repos-panel-checking = Verificando
endpoint-repos-panel-add = Incluir
endpoint-repos-panel-fingerprint = Impressão da chave  { $fingerprint }
endpoint-repos-panel-saving = Salvando
endpoint-repos-panel-install = Instalar
endpoint-repos-panel-update = Atualizar
endpoint-repos-panel-added-by-you = incluída por você
endpoint-repos-panel-version = v{ $version }
endpoint-repos-panel-update-to = Atualizar para v{ $version }
endpoint-repos-panel-add-value = Incluir o valor
endpoint-repos-panel-change = Mudar { $fields }
endpoint-repos-panel-asks-for = Pede { $fields }.
endpoint-repos-panel-by-hand = Incluir uma à mão
endpoint-repos-panel-name = Nome
endpoint-repos-panel-refreshing = Atualizando
endpoint-repos-panel-refresh = Atualizar listas
# A source list link (anibeam://add-repo) asks before adding, or says why it adds nothing
endpoint-repos-panel-link-ask = Incluir esta lista de fontes a partir do link?
endpoint-repos-panel-link-no-url = Este link não tem o endereço de uma lista de fontes.
endpoint-repos-panel-link-not-a-url = Não foi possível ler o endereço da lista de fontes neste link.
endpoint-repos-panel-link-not-https = O endereço da lista de fontes neste link não usa https, então nada foi incluído.
endpoint-repos-panel-adult-name = { $name } (18+)

## SourceAttach.qml

source-attach-placeholder = Cole o endereço de uma lista de fontes
source-attach-what = O que é uma lista de fontes?
source-attach-recent = Usadas antes
source-attach-added = { $count ->
    [one] { $name } incluída: { $count } fonte ativada.
   *[other] { $name } incluída: { $count } fontes ativadas.
}
source-attach-added-none = { $name } incluída. Nenhuma fonte nova para ativar.
source-attach-waiting = { $count ->
    [one] { $names } pede um valor primeiro.
   *[other] { $names } pedem um valor primeiro.
}
source-attach-fill-in = Preencher

## ScheduleSheet.qml

schedule-episodes-range = Episódios { $first } a { $last }
schedule-day-format = ddd, d MMM yyyy
schedule-month-format = MMMM 'de' yyyy
schedule-tile-day-format = d MMM
schedule-tile-month-format = MMM yyyy
schedule-some-time-in = Em algum momento de { $year }
schedule-no-date-yet = Sem data ainda
schedule-tile-guess = ≈ { $date }
schedule-tile-no-date = Sem data
schedule-tile-last = Último
schedule-tile-out = Lançado
schedule-ends-at = Termina no episódio { $number }
schedule-dated-by-site = { $count } datados pelo { $site }
schedule-dated-by-record = { $count } dos metadados
schedule-set-by-you = { $count } definidos por você
schedule-guessed-weekly = { $count } estimados semanalmente
schedule-nothing-set = Nada definido ainda
schedule-saved = Salvo
schedule-cleared = Notas de programação apagadas
schedule-title = Episódios e datas
schedule-season = Temporada { $number }
schedule-ask-agent = Perguntar ao { $agent }
schedule-done-pasting = Concluir
schedule-paste-list = Colar uma lista
schedule-agent-looking = { $agent } está buscando as datas. Nada é salvo até você clicar em Salvar.
schedule-agent-stopped = { $agent } parou: { $error }
schedule-stop = Parar
schedule-paste-placeholder = Cole uma lista de lançamentos, uma tabela ou um post
schedule-show-more = Mostrar mais episódios
schedule-picked-one = Episódio { $number }:
schedule-picked = { $count ->
    [one] { $count } episódio:
   *[other] { $count } episódios:
}
schedule-date-placeholder = 7 jan, março 2027, 2027
schedule-set-date = Definir data
schedule-weekly = Semanal
schedule-not-last = Não é o último
schedule-last-episode = Último episódio
schedule-clear-date = Apagar data

## ShowPage.qml

show-title = Série
show-runtime-each = { $runtime } cada
show-add-to-list = Incluir na lista
show-moving-to = Movendo para { $list }
show-moved-to = Movido para { $list }
show-relation-related = Relacionado
show-relation-format = { $relation }, { $format }
show-no-poster = Sem pôster
show-reading-anilist = Lendo o AniList
show-not-in-library = Fora da sua biblioteca
show-get-episodes = Baixar episódios
show-trailer = Trailer
show-forecast = { $percent }% para você
show-because-you-watched = Porque você assistiu
show-hidden-loved = { $count ->
    [one] Corresponde a uma tag oculta de que você costuma gostar
   *[other] Corresponde a { $count } tags ocultas de que você costuma gostar
}
show-you-gave-it = Você deu { $score }
show-story = História
show-related = Relacionados
show-recommendations = Recomendações
show-from-anilist = Do AniList
show-reading-rest = Lendo o resto do AniList

## ConnectSheet.qml

connect-connected-to = Conectado ao { $name }
connect-connect-to = Conectar { $name }
connect-did-not-finish = O login não terminou
connect-finish-in-browser = Termine no navegador
connect-signed-in-anilist = Conectado como { $account }. Sua lista está na página Assistindo.
connect-signed-in-mal = Conectado como { $account }. Os episódios são marcados lá enquanto você assiste.
connect-page-open = A página de login do { $name } está aberta no seu navegador. Aprove o Anibeam lá e esta janela vai fechar automaticamente.
connect-page-opening = Abrindo a página de login do { $name } no seu navegador.
connect-open-watching = Abrir Assistindo
connect-done = Pronto
connect-open-again = Abrir a página de login de novo
connect-client-secret = Client secret
connect-save-try-again = Salvar e tentar de novo
connect-change-client-id = Mudar o Client ID
connect-step-create-anilist = Crie o client no AniList
connect-step-create-mal = Crie o app no MyAnimeList
connect-step-create-anilist-body = Abra as configurações de desenvolvedor do AniList, crie um novo client e cole este endereço no campo Redirect URL exatamente como está aqui.
connect-step-create-mal-body = Abra a página da API do MyAnimeList, crie um ID com App Type "other" e cole este endereço no campo App Redirect URL exatamente como está aqui.
connect-open-developer-page = Abrir a página de desenvolvedor
connect-copy-address = Copiar o endereço
connect-step-paste-id = Cole o ID do app
connect-step-paste-id-anilist = O AniList o chama de Client ID: o número na página do seu novo client.
connect-step-paste-id-mal = O MyAnimeList o chama de Client ID: o texto longo na página do seu novo app.
connect-client-id = Client ID
connect-client-secret-web = Client secret (só para apps Web)
connect-step-connect-body = Seu navegador vai abrir para você entrar no { $name } e aprovar o Anibeam.

## SettingsPage

settings-title = Configurações
settings-search-placeholder = Buscar configurações
settings-needs-attention = Requer atenção
settings-section-library = Biblioteca
settings-section-player = Player
settings-section-accounts = Contas
settings-section-appearance = Aparência
settings-section-playback = Reprodução
settings-section-keys = Teclado
settings-section-downloads = Downloads
settings-section-tracking = Acompanhamento
settings-section-connections = Conexões
settings-section-plugins = Plugins
settings-section-browse = Explorar
settings-section-storage = Dados e armazenamento
settings-section-security = Segurança e privacidade
settings-section-advanced = Avançado
settings-section-about = Sobre
settings-section-supporters = Apoiadores
settings-section-developer = Desenvolvedor
settings-results =
    { $count ->
        [one] { $count } configuração encontrada
       *[other] { $count } configurações encontradas
    }
settings-results-none = Nada encontrado

settings-find-folders =
    .words = incluir pasta verificar escanear remover fonte caminho coleção folder scan
settings-find-matching =
    .words = metadados info série provedor anilist tvmaze ordem vínculo vincular
settings-find-hidden-shows =
    .words = oculto ocultas mostrar revelar
settings-find-hidden-airing =
    .words = sem interesse no ar série mostrar de novo
settings-find-calendar =
    .words = calendário ics ical no ar programação assinar
settings-find-anime-lists =
    .words = anilist myanimelist mal entrar conectar login conta desconectar tracker lista
settings-find-main-list =
    .words = progresso cards principal tracker lista
settings-find-sync-now =
    .words = atualizar sincronizar progresso listas tracker
settings-find-on-hold =
    .words = em pausa pausado inativo parado dias
settings-find-language =
    .words = idioma língua tradução locale inglês português
settings-find-title-language =
    .words = título romaji inglês japonês nome
settings-find-mode =
    .words = escuro claro sistema tema noite modo
settings-find-theme =
    .words = cor cores terminal desktop sistema tema origem kitty esquema base16 escuro claro destaque realce
settings-find-text-size =
    .words = fonte letra palavras maior menor tamanho zoom escala ler acessibilidade texto
settings-find-density =
    .words = compacto confortável espaçamento tamanho densidade
settings-find-poster-size =
    .words = cards pequeno médio grande pôster
settings-find-grid-display =
    .words = compacta confortável grade cards pôsteres títulos abaixo exibição layout
settings-find-out-now =
    .words = no ar já saiu cards lista linhas estilo banner pôsteres
settings-find-out-now-cards =
    .words = no ar já saiu grade colunas linhas layout
settings-find-reduce-motion =
    .words = animação acessibilidade movimento
settings-find-app-icon =
    .words = logo ícone launcher dock barra de tarefas janela escuro
settings-find-skip-intros =
    .words = abertura op pular automático aniskip capítulos
settings-find-skip-outros =
    .words = encerramento ed créditos pular automático aniskip

settings-find-mpv-settings =
    .words = mpv.conf config avançado configuração
settings-find-discord =
    .words = discord rich presence status perfil
settings-find-next-episode =
    .words = próximo botão título reprodução automática fim
settings-find-subtitle-languages =
    .words = idioma faixa legendas subs
settings-find-audio-languages =
    .words = idioma faixa dublagem japonês áudio
settings-find-start-over =
    .words = redefinir padrão estilo legenda
settings-find-size =
    .words = escala tamanho legenda
settings-find-position =
    .words = altura margem posição legenda
settings-find-styled =
    .words = ass sobrepor forçar estilizada
settings-find-font =
    .words = fonte tipo letra
settings-find-text-colour =
    .words = cor cores texto
settings-find-outline =
    .words = borda contorno
settings-find-background =
    .words = caixa opacidade fundo
settings-find-bold =
    .words = peso negrito
settings-find-keys-player =
    .words = teclado atalhos teclas
settings-find-keys-player-around =
    .words = teclado atalhos tela cheia próximo anterior episódio voltar
settings-find-keys-around =
    .words = teclado atalhos voltar avançar botão direito menu tela cheia
settings-find-keys-anywhere =
    .words = teclado atalhos teclas configurações sair
settings-find-torrent-client =
    .words = qbittorrent senha usuário endereço webui seedbox cliente torrent
settings-find-next-few =
    .words = contínuo episódios à frente excluir assistidos manter disco espaço
settings-find-seeding =
    .words = semear semeadura seed seeding upload envio proporção ratio torrent salas
settings-find-unsubscribe =
    .words = deixar de seguir feeds concluídas
settings-find-delete-watched =
    .words = excluir apagar assistidos vistos séries liberar espaço disco limpar lixeira
settings-find-last-search =
    .words = downloads busca lembrar
settings-find-search-sources =
    .words = endpoints feeds config fontes
settings-find-source-lists =
    .words = repo repos endpoint assinado endpoints jackett prowlarr lista fontes
settings-find-share-tailscale =
    .words = celular android tailnet remoto host compartilhar
settings-find-stream =
    .words = streaming reproduzir transmitir episódios celular arquivos
settings-find-devices =
    .words = confiar confiável desativar bloquear dispositivo tailscale
settings-find-paired =
    .words = parear pareamento pareado desparear celular dispositivo remover código
settings-find-back-up =
    .words = exportar backup arquivo json
settings-find-restore =
    .words = importar restaurar arquivo json
settings-find-image-cache =
    .words = pôsteres limpar imagens disco cache
settings-find-files =
    .words = banco de dados dados config cache pasta caminho
settings-find-help-folders =
    .words = ajuda pasta estrutura nomes episódios temporadas filmes arquivos
settings-find-help-else =
    .words = ajuda configuração introdução passo a passo relatar bug problema issue
settings-find-version =
    .words = versão build novidades changelog
settings-find-setup =
    .words = primeira execução passo a passo introdução configurar de novo
settings-find-updates =
    .words = estável nightly canal verificar atualizações
settings-find-developer-options =
    .words = debug depuração tempo desenvolvedor
settings-find-ratings =
    .words = imdb créditos notas
settings-find-tmdb =
    .words = tmdb themoviedb créditos filmes cinema
settings-find-usage =
    .words = registro uso telemetria estatísticas enviar exportar
settings-find-licenses =
    .words = código aberto licenças gpl legal
settings-find-privacy-policy =
    .words = política privacidade legal
settings-find-supporters =
    .words = apoiar doar patreon ko-fi kofi patrocinar discord
settings-find-time-format =
    .words = relógio hora 12h 24h formato am pm
settings-find-date-format =
    .words = data calendário aaaa yyyy mm dd formato
settings-find-update-after-watching =
    .words = auto marcar atualizar progresso tracker assistido
settings-find-open-menu-on-add =
    .words = acompanhamento menu incluir biblioteca perguntar
settings-find-show-airing-time =
    .words = próximo episódio no ar contagem regressiva programação hora
settings-find-show-recommended =
    .words = recomendados para você descoberta início ocultar mostrar

## SettingsDownloadsTab

settings-downloads-title = Downloads
settings-downloads-torrent-trying = Tentando { $client }.
settings-downloads-torrent-answered = Conectado ao { $client } { $version }.
settings-downloads-torrent-failed = { $client } não conectou. Confira o endereço e a senha acima e teste de novo.
settings-downloads-torrent-untried = Ainda não testado.
settings-downloads-password-saved = Há uma senha salva aqui para este cliente.
settings-downloads-password-anirss = Usando a senha que o ajudante de busca salvou; salve uma aqui para não depender dela.
settings-downloads-password-none = Nenhuma senha salva. Um cliente que dispensa login para esta máquina não precisa de uma.
settings-downloads-torrent-title = Cliente de torrent
settings-downloads-which-client = Qual cliente
settings-downloads-pick-for-me = Auto
settings-downloads-my-own = O meu
settings-downloads-built-in = Embutido
settings-downloads-add-client = Incluir
settings-downloads-name = Nome
settings-downloads-name-placeholder = Com o nome do endereço
settings-downloads-address = Endereço
settings-downloads-username = Usuário
settings-downloads-password = Senha
settings-downloads-secret-saved = Salva
settings-downloads-secret-unset = Não definida
settings-downloads-save-to = Salvar em
settings-downloads-save-to-client = A pasta do próprio qBittorrent
settings-downloads-save-to-reset = Redefinir
settings-downloads-save-to-pick = Salvar downloads em
settings-downloads-connection = Conexão
settings-downloads-details = Detalhes
settings-downloads-details-torrent = Erro retornado pelo { $client }.
settings-downloads-test-trying = Tentando
settings-downloads-test-save = Salvar e testar
settings-downloads-test = Testar
settings-downloads-roll-title = Downloads contínuos
settings-downloads-roll-big = Ativar automaticamente em séries longas
settings-downloads-roll-ahead = Episódios à frente
settings-downloads-unit-episodes = episódios
settings-downloads-roll-over = Contínuo para séries com mais de
settings-downloads-roll-watched = Episódios assistidos
settings-downloads-roll-delete = Excluir episódios assistidos
settings-downloads-keep-behind = Episódios assistidos a manter
settings-downloads-seeding-title = Semeadura
settings-downloads-seeding-rooms = Salas de assistir juntos
settings-downloads-disk-title = Espaço em disco
settings-downloads-watched-on-disk = Episódios assistidos no disco
settings-downloads-watched-none = Nenhum
settings-downloads-subscriptions-title = Séries seguidas e buscas
settings-downloads-last-search = Manter a última busca
settings-downloads-prune = Deixar de seguir séries concluídas
settings-downloads-magnet = Links magnet
settings-downloads-magnet-anibeam = O Anibeam abre
settings-downloads-magnet-other = Outro app abre
settings-downloads-magnet-none = Nenhum app abre
settings-downloads-magnet-use = Abrir no Anibeam
settings-downloads-unsaved = Mudanças não salvas
settings-downloads-discard = Descartar

## SettingsDeveloperTab

settings-developer-title = Desenvolvedor
settings-developer-ms = { $ms } ms
settings-developer-mb = { $mb } MB
settings-developer-seconds = { $seconds } s
settings-developer-switches = Opções
settings-developer-load-images = Carregar imagens
settings-developer-overlay = Sobreposição de carga
settings-developer-hitboxes = Sobreposição de hitboxes (F3, G)
settings-developer-read-cache = Guardar leituras da biblioteca
settings-developer-poster-pool = Pré-carregar pôsteres
settings-developer-options = Opções de desenvolvedor
settings-developer-memory = Memória
settings-developer-memory-unknown = Este sistema não informa quanta memória o app usa.
settings-developer-in-use = Em uso
settings-developer-peak = Pico
settings-developer-heap = Heap
settings-developer-files-mapped = Arquivos mapeados
settings-developer-threads = Threads
settings-developer-give-back = Liberar memória
settings-developer-released = { $before } para { $after }
settings-developer-free-now = Liberar agora
settings-developer-images-total = Imagens desde o início
settings-developer-images-total-line = { $decodes } decodificadas, { $pixels } de pixels a partir de { $disk } no disco, { $ms } ms
settings-developer-loads = Cargas de página
settings-developer-touring = Medindo, { $at } de { $steps }
settings-developer-tour = Medir todas as páginas
settings-developer-copy-report = Copiar relatório
settings-developer-col-page = Página
settings-developer-col-built = Montada
settings-developer-col-painted = Pintada
settings-developer-col-settled = Assentada
settings-developer-col-calls = Chamadas, dados
settings-developer-col-decodes = Decodificações, tempo, pixels
settings-developer-col-items = Itens
settings-developer-col-offscreen = Imagens fora da tela
settings-developer-col-memory = Memória
settings-developer-load-no-images = { $page }, sem imagens
settings-developer-offscreen-of = { $offscreen } de { $total }
settings-developer-loads-empty = Abra qualquer página e ela aparece aqui.
settings-developer-load-images-off = { $page }, imagens desativadas
settings-developer-load-frames = { $frames } quadros pintados durante a carga; o maior intervalo entre quadros foi { $gap }.
settings-developer-load-frames-timed-out = { $frames } quadros pintados durante a carga; o maior intervalo entre quadros foi { $gap }. Tempo esgotado esperando as imagens após 15 s.
settings-developer-built = Montada
settings-developer-settled = Assentada
settings-developer-core-data = Dados do core
settings-developer-pixels = Pixels decodificados
settings-developer-page-items = Itens na página
settings-developer-cached-images = Imagens já na memória
settings-developer-calls = Chamadas ao core, as mais lentas primeiro
settings-developer-call-cached = { $name }  { $ms } ms  { $size }  em cache
settings-developer-call = { $name }  { $ms } ms  { $size }  core { $core }, para o QML { $qml }
settings-developer-decodes = Decodificações mais lentas
settings-developer-decodes-line = { $count } decodificações seguidas na thread de imagens, { $span } da primeira à última; { $requests } pedidas, { $cached } já decodificadas, { $blocked } bloqueadas
settings-developer-decode = { $ms } ms  { $srcW }x{ $srcH } para { $w }x{ $h }  { $size }
settings-developer-decodes-none = Nada decodificado: todas as imagens já estavam na memória.
settings-developer-images-were-off = As imagens estavam desativadas.
settings-developer-scene = Do que a página é feita
settings-developer-scene-line = { $items } itens, { $offscreen } fora da janela; { $texts } textos, { $shapes } formas, { $icons } ícones; { $images } imagens, { $imagesOffscreen } delas fora da janela ocupando { $size }
settings-developer-copy-load = Copiar esta carga
settings-developer-tour-title = Todas as páginas, com e sem imagens
settings-developer-col-built-on = Montada, com imagens
settings-developer-col-built-off = Montada, sem imagens
settings-developer-col-settled-on = Assentada, com
settings-developer-col-settled-off = Assentada, sem
settings-developer-col-decodes-time = Decodificações, tempo
settings-developer-col-data = Dados
settings-developer-tour-peak = Pico de memória durante a medição { $size }
settings-developer-events = Eventos
settings-developer-event-rate = { $kind } { $count }/min, { $size }
settings-developer-events-filter = Filtrar por palavras, tipo ou etapa
settings-developer-event-plain = { $message }   (simples: { $plain })
settings-developer-copy-events = Copiar eventos

## SettingsKeysTab

settings-keys-title = Teclado
settings-keys-player = No player
settings-keys-player-around = Navegando no player
settings-keys-around = Navegação
settings-keys-anywhere = Em qualquer lugar

## KeyHelp

key-help-title = Atalhos de teclado
key-help-group-playback = Reprodução
key-help-group-navigation = Navegação
key-help-group-library = Biblioteca
key-help-key-space = Espaço / K
key-help-key-left-right = Esquerda / Direita
key-help-key-ctrl-right = Ctrl+Direita
key-help-key-backspace = Backspace
key-help-key-up-down = Cima / Baixo
key-help-key-hold = Segurar o vídeo
key-help-key-page = Page Up / Page Down
key-help-key-home-end = Home / End
key-help-key-escape = Esc
key-help-key-alt-left = Alt+Esquerda
key-help-key-alt-right = Alt+Direita
key-help-key-shift-f10 = Shift+F10
key-help-key-ctrl-k = Ctrl+K
key-help-key-search = / ou Ctrl+F
key-help-key-ctrl-f = Ctrl+F
key-help-key-ctrl-space = Ctrl+Espaço
key-help-key-shift-space = Shift+Espaço
key-help-key-ctrl-a = Ctrl+A
key-help-key-ctrl-l = Ctrl+L
key-help-key-ctrl-comma = Ctrl+,
key-help-key-ctrl-q = Ctrl+Q
key-help-play-pause = Reproduzir ou pausar
key-help-seek-5 = Pular 5 s
key-help-seek-10 = Pular 10 s
key-help-skip = Pular abertura ou créditos, ou avançar 90 s
key-help-frame-step = Um quadro para trás ou para frente
key-help-speed = Mais lento ou mais rápido, de 0,25 em 0,25
key-help-normal-speed = Velocidade normal
key-help-volume = Volume 5 para cima ou para baixo
key-help-mute = Silenciar
key-help-subtitles-toggle = Ativar ou desativar legendas
key-help-subtitle-delay = Legenda 100 ms antes ou depois
key-help-audio-delay = Áudio 100 ms antes ou depois
key-help-hold-speed = Velocidade 2× enquanto segura
key-help-screenshot = Salvar uma captura em Imagens
key-help-episode = Próximo episódio ou anterior
key-help-chapter = Capítulo anterior ou próximo
key-help-start-end = Ir para o início ou os créditos
key-help-fullscreen = Tela cheia
key-help-escape-player = Fecha o que está aberto, ou sai da tela cheia, ou sai do player
key-help-toggle-list = Mostrar ou ocultar esta lista
key-help-library-search = Biblioteca e busca
key-help-search-page = Buscar nesta página
key-help-activity = Atividade
key-help-settings = Configurações
key-help-quit = Sair
key-help-forward = Avançar
key-help-escape-app = Fecha o que está aberto, ou volta
key-help-context-menu = O menu do botão direito
key-help-pick-card = Selecionar um card para agir em vários
key-help-pick-range = Selecionar todos os cards até este
key-help-pick-all = Selecionar todos os cards visíveis

## SettingsAboutTab

settings-about-title = Sobre
settings-about-update-failed = A atualização não terminou. Tente de novo, ou baixe pela página da versão.
settings-about-update-ready = A { $version } está pronta para instalar.
settings-about-update-command = A { $version } está disponível. Atualize com { $command }
settings-about-update-progress = { $headline }, { $detail }
settings-about-update-source = A { $version } está disponível. Esta cópia foi compilada do código: faça pull e recompile.
settings-about-update-elsewhere = A { $version } está disponível, sem instalador para este computador.
settings-about-version = Versão
settings-about-build = Anibeam { $build }
settings-about-whats-new = Novidades
settings-about-install = Instalar { $version }
settings-about-setup = Configuração inicial
settings-about-run-setup = Rodar a configuração de novo
settings-about-updates = Atualizações
settings-about-stable = Estável
settings-about-nightly = Nightly
settings-about-check-now = Verificar agora
settings-about-developer = Opções de desenvolvedor
settings-about-credits = Créditos
settings-about-usage = Registro de uso
settings-usage-keep = Manter um registro de uso local
settings-usage-summary = { $days ->
    [one] { $days } dia
   *[other] { $days } dias
}, { $events ->
    [one] { $events } registro
   *[other] { $events } registros
}
settings-usage-empty = Nada registrado ainda
settings-usage-download = Baixar
settings-usage-filter = Registro de uso (*.json)
settings-usage-send = Baixar e enviar
settings-usage-clear = Limpar
settings-usage-clear-confirm = Limpar o registro de uso?
settings-usage-preview-title = O que será enviado
settings-usage-preview-send = Enviar uma vez
settings-usage-saved = Salvo em { $path }
settings-usage-sent = Registro de uso enviado. Obrigado.
settings-usage-send-failed = Não foi possível enviar o registro de uso: { $error }
settings-usage-send-not-started = Não foi possível começar o envio. O arquivo está salvo em { $path }
settings-usage-cleared = Registro de uso limpo
settings-about-ratings = Notas
settings-about-ratings-helper = Informações cedidas pelo IMDb (https://www.imdb.com). Usadas com permissão.
settings-about-series-helper = AniList e TVmaze. Detalhes de episódios e imagens do ani.zip, com dados do AniDB e do TheTVDB. Tempos de pulo do AniSkip.
settings-about-logos-credit = Logos transparentes cedidos por fanart.tv
settings-about-tmdb-credit = Este produto usa a API do TMDB, mas não é endossado nem certificado pelo TMDB.
settings-about-contribute = Contribuir
settings-about-help-contribute = Ajudar a contribuir
settings-about-help-translate = Ajudar a traduzir
settings-about-legal = Avisos legais e créditos
settings-about-licenses = Licenças de código aberto
settings-about-privacy-policy = Política de privacidade
settings-about-link-website = Site
settings-about-link-discord = Discord
settings-about-link-github = GitHub
settings-player-title = Player
settings-tracking-title = Acompanhamento
settings-tracking-behavior = Comportamento
settings-tracking-update-after-watching = Atualizar progresso após assistir
settings-tracking-open-menu-on-add = Abrir menu de acompanhamento ao incluir na biblioteca
settings-tracking-show-airing-time = Mostrar horário do próximo episódio
settings-connections-title = Conexões
settings-connections-tailnet-details = Endereços e dispositivos da Tailnet
settings-connections-open-advanced = Abrir em Avançado

## SettingsPluginsTab

settings-plugins-title = Plugins
settings-plugins-empty = Nenhum plugin instalado
settings-plugins-languages = Idiomas
settings-plugins-language-progress =
    { $done ->
        [one] { $done } de { $total } traduzido
       *[other] { $done } de { $total } traduzidos
    }
settings-plugins-language-changes =
    { $count ->
        [one] { $count } palavra alterada
       *[other] { $count } palavras alteradas
    }
settings-plugins-language-problems =
    { $count ->
        [one] { $count } erro nos arquivos
       *[other] { $count } erros nos arquivos
    }
settings-plugins-open-folder = Abrir a pasta de idiomas
settings-browse-title = Explorar
settings-browse-discovery = Descoberta
settings-browse-show-recommended = Mostrar Recomendados para você
settings-browse-airing = No ar agora
settings-appearance-datetime = Data e hora
settings-appearance-time-format = Formato de hora
settings-appearance-date-format = Formato de data
settings-appearance-format-system = Sistema
settings-appearance-time-24h = 24 horas
settings-appearance-time-12h = 12 horas
settings-storage-title = Dados e armazenamento
settings-security-title = Segurança e privacidade
settings-advanced-title = Avançado
settings-advanced-tailnet = Tailnet
settings-supporters-title = Apoiadores
settings-supporters-ways = Apoiar o Anibeam
settings-supporters-coming-soon = Em breve
settings-supporters-contact = Comunidade
settings-supporters-join-discord = Entrar no Discord

## SettingsPlaybackTab

settings-playback-title = Reprodução
settings-playback-skip-intros = Pular aberturas
settings-playback-skip-intros-tip = Avança sozinho pela abertura quando o tempo é conhecido. Um botão Desfazer leva você de volta.
settings-playback-skip-outros = Pular créditos
settings-playback-skip-outros-tip = Avança sozinho pelo encerramento e créditos quando o tempo é conhecido. Um botão Desfazer leva você de volta.
settings-playback-name-next = Mostrar o título do próximo episódio
settings-playback-name-next-tip = Desativado, o botão de próximo episódio perto do fim mostra só o número para evitar spoilers.
settings-playback-crop-bars = Recortar barras pretas
settings-playback-crop-bars-tip = Remove barras que fazem parte do vídeo para a imagem preencher mais da sua tela. Nada da imagem real se perde.
settings-playback-languages = Idiomas
settings-playback-subtitle-languages = Idiomas da legenda
settings-playback-subtitle-languages-tip = Cada episódio começa com o primeiro idioma da sua lista que tem legenda no arquivo.
settings-playback-audio-languages = Idiomas do áudio
settings-playback-audio-languages-tip = Cada episódio começa com o primeiro idioma falado da sua lista disponível no arquivo.
settings-playback-language-more = Mais
settings-playback-language-up = Subir { $language }
settings-playback-language-remove = Remover { $language }
settings-playback-language-files = { $count ->
    [one] { $count } arquivo: { $spellings }
   *[other] { $count } arquivos: { $spellings }
}
settings-playback-scan = Verificar biblioteca
settings-playback-scan-tip = Lê quais idiomas de legenda e áudio seus vídeos têm para você poder escolher entre eles. Não altera nenhum arquivo.
settings-playback-scan-stop = Parar verificação
settings-playback-discord = Mostrar o que você assiste no Discord
settings-playback-discord-check-failed = O Anibeam não conseguiu verificar o Discord agora. Tente de novo em instantes.
settings-playback-discord-unavailable = Esta versão não tem aplicativo do Discord.
settings-playback-discord-connected = Conectado ao Discord
settings-playback-discord-not-connected = Não conectado
settings-playback-discord-no-discord = Nenhum Discord encontrado
settings-playback-discord-refused = O Discord recusou: { $reason }
discord-ask-wants = { $name } quer entrar
discord-ask-start-room = Criar sala
discord-ask-let-in = Deixar entrar
discord-ask-no = Não
settings-playback-discord-blocked = Bloqueados no Discord
room-panel-discord = No Discord
room-panel-discord-open = Aberta
room-panel-discord-invite = Só com convite
room-panel-control = Quem controla a reprodução
room-panel-control-everyone = Todos
room-panel-control-host = Só o anfitrião
room-panel-control-about = Define quem pode reproduzir, pausar e pular para toda a sala
room-panel-control-about-episode = Só o anfitrião escolhe qual episódio a sala assiste
settings-playback-advanced = Avançado
settings-playback-my-mpv = Usar minhas config. do mpv
settings-playback-no-mpv-conf = Nenhum arquivo de config. do mpv encontrado. Coloque suas opções em mpv.conf e ative isto.

## SliderRow

slider-row-spoken-unit = { $name }, em { $unit }
slider-row-readout = { $value } { $unit }

## SettingsAccountsTab

settings-accounts-title = Contas
settings-accounts-syncing = Sincronizando suas listas
settings-accounts-synced = Listas sincronizadas
settings-accounts-lists = Suas listas de anime
settings-accounts-progress = Progresso

settings-accounts-main-list = Lista principal
settings-accounts-local-lists = Listas neste computador
settings-accounts-local-lists-helper =
    { $count ->
        [one] Uma série tem
       *[other] { $count } séries têm
    } status ou nota só aqui.
settings-accounts-nothing-to-move = Nada mais para mover
settings-accounts-sync-now = Sincronizar agora
settings-accounts-move-on-hold = Mover para Em pausa
settings-accounts-after-line = Dias sem assistir um episódio
settings-accounts-days-unit = dias

## SettingsAccountsTab: the phone app

settings-phone-online = Online
settings-phone-offline = Offline
settings-phone-untrusted = Sem acesso a este computador
settings-phone-stream = Transmitir episódios
settings-phone-host-service = Serviço de host
settings-tailnet-home-network = Compartilhar na rede doméstica
settings-phone-not-running = Parado
settings-phone-running = Rodando
settings-phone-copy-command = Copiar comando
settings-phone-command-copied = Comando copiado
settings-phone-nobody = Sem acesso: o Tailscale não informou um usuário para este dispositivo
settings-phone-people = Pessoas
settings-phone-own-profile = O perfil deste computador
settings-phone-person-own-devices =
    { $count ->
        [0] Este computador
        [one] Este computador e { $count } dispositivo
       *[other] Este computador e { $count } dispositivos
    }
settings-phone-person-devices =
    { $count ->
        [one] { $count } dispositivo
       *[other] { $count } dispositivos
    }
settings-phone-devices = Dispositivos na sua tailnet
settings-phone-address-copied = Endereço copiado

## SettingsConnectionsTab: host

settings-host-title = Host
settings-computers-title = Computadores
settings-computers-intro = Outros computadores com Anibeam cujas bibliotecas este lê. Adicione um pelo endereço que as configurações de Host dele mostram.
settings-computers-address = Endereço, como desk:8790
settings-computers-add = Adicionar
settings-computers-none = Nenhum computador adicionado ainda.
settings-computers-test = Testar
settings-computers-testing = Testando…
settings-computers-pair = Parear
settings-computers-forget = Esquecer
settings-computers-forget-question = Parar de ler { $name }?
settings-computers-state-unread = Ainda não lido
settings-computers-state-online = On-line · { $series } séries · { $episodes } episódios
settings-computers-state-offline = Indisponível
settings-computers-state-pair-first = Pareie para ler
settings-computers-paired = Pareado
settings-computers-unpaired = Pareie para enviar e editar
settings-computers-test-serving = { $name } compartilha { $series } séries e { $episodes } episódios com este computador.
settings-computers-test-not-sharing = { $name } respondeu, mas não compartilha a biblioteca: { $reason }
settings-computers-test-needs-pairing = Esse computador só responde depois de pareado. Pareie primeiro.
settings-computers-test-refused = Esse computador recusou: { $reason }
settings-computers-test-unreachable = Não foi possível conectar: { $reason }
settings-computers-test-not-anibeam = Isso não é o Anibeam: { $reason }
settings-computers-pair-title = Parear com { $host }
settings-computers-pair-code = Confira se { $host } mostra este código e escolha Confiar nos dois computadores.
settings-computers-pair-trust = Confiar
settings-computers-pair-waiting = Esperando { $host } confiar neste computador…
settings-computers-pair-done = Pareado com { $host }.
settings-computers-pair-declined = O outro computador não confiou no pareamento.
settings-computers-pair-failed = Não foi possível parear com esse computador: { $reason }
settings-computers-default = Mostradas por padrão
settings-computers-default-line = As bibliotecas que Biblioteca e Início mostram quando o Anibeam abre.
library-picker-button = Mostrar bibliotecas
library-picker-title = Bibliotecas mostradas
library-picker-here = Este computador
library-picker-away = Indisponível, mostrando o que tinha por último
library-picker-fallback = Exibida porque nenhuma outra biblioteca pôde ser lida
settings-host-switch = Hospedar sua biblioteca para outros dispositivos
settings-host-starting = Iniciando
settings-host-stopping = Parando
settings-host-failed = Não foi possível iniciar: { $reason }
settings-host-stop-failed = Não foi possível parar: { $reason }
settings-host-failed-unknown = erro desconhecido
settings-host-on-while-open = Hospedando só enquanto o Anibeam estiver aberto
settings-host-running = Rodando, mesmo após sair da sessão e reiniciar
settings-host-running-session = Rodando só enquanto você estiver na sessão
settings-host-reach = Dispositivos que podem assistir
settings-host-reach-none = Ainda não há outros dispositivos na sua tailnet

## SettingsAboutTab: the questions people ask most

settings-about-help = Ajuda
settings-help-folders = Como devem ser minhas pastas?
settings-help-more = Outra coisa?
settings-help-report = Relatar um problema

## SettingsPlaybackTab: subtitles

settings-subtitles-title = Legendas
settings-subtitles-reset-done = Estilo das legendas restaurado ao padrão
settings-subtitles-size = Tamanho
settings-subtitles-position = Posição
settings-subtitles-top = Em cima
settings-subtitles-middle = No meio
settings-subtitles-bottom = Embaixo
settings-subtitles-styled = Legendas estilizadas
settings-subtitles-styled-tip = Algumas legendas vêm com fontes, cores e tamanhos próprios. Escolha quanto disso manter.
settings-subtitles-as-made = Como foram feitas
settings-subtitles-as-made-tip = Exatamente como o autor fez. Nenhuma das suas configurações acima se aplica.
settings-subtitles-size-only = Meu tamanho
settings-subtitles-size-only-tip = Mantém as fontes e cores do autor, usando o seu tamanho e a sua posição.
settings-subtitles-mine = Meu estilo
settings-subtitles-mine-tip = Usa a sua fonte, cores e tamanho para as falas. Placas na tela ficam como foram feitas.
settings-subtitles-font = Fonte
settings-subtitles-font-default = Padrão
settings-subtitles-font-search = Buscar fontes
settings-subtitles-bold = Negrito
settings-subtitles-text-colour = Cor do texto
settings-subtitles-outline = Contorno
settings-subtitles-outline-colour = Cor do contorno
settings-subtitles-shadow = Sombra
settings-subtitles-box = Caixa de fundo
settings-subtitles-start-over = Restaurar estilo das legendas
settings-subtitles-reset = Redefinir
privacy-hidden-name = Oculto

## SettingsAboutTab: storage and backup

settings-data-backed-up = Backup salvo em { $path }
settings-data-restore-finished = Restauração concluída
settings-data-images-removed =
    { $count ->
        [one] { $count } imagem removida
       *[other] { $count } imagens removidas
    }
settings-data-summary = { $parts }.
settings-data-summary-folders =
    { $count ->
        [one] { $count } pasta incluída
       *[other] { $count } pastas incluídas
    }
settings-data-summary-series = { $count } séries criadas
settings-data-summary-matches =
    { $count ->
        [one] { $count } vínculo aplicado
       *[other] { $count } vínculos aplicados
    }
settings-data-summary-views =
    { $views ->
        [one] { $views } visualização
       *[other] { $views } visualizações
    } e { $episodes ->
        [one] { $episodes } episódio concluído
       *[other] { $episodes } episódios concluídos
    } mesclados
settings-data-summary-resume-points =
    { $count ->
        [one] { $count } ponto de retomada mesclado
       *[other] { $count } pontos de retomada mesclados
    }
settings-data-summary-accounts =
    { $count ->
        [one] { $count } conta de lista importada
       *[other] { $count } contas de lista importadas
    }
settings-data-summary-fixes =
    { $count ->
        [one] Correções salvas aplicadas a { $count } arquivo.
       *[other] Correções salvas aplicadas a { $count } arquivos.
    }
settings-data-summary-unavailable =
    { $count ->
        [one] { $count } pasta não foi encontrada neste computador.
       *[other] { $count } pastas não foram encontradas neste computador.
    }
settings-data-summary-left-out = Deixados de fora: { $fields }.
settings-data-backup = Backup
settings-data-back-up-library = Fazer backup da biblioteca
settings-data-last-written = Última gravação em { $path }
settings-data-open-folder = Abrir pasta
settings-data-private = Incluir logins, salvos como texto simples
settings-data-restore-from = Restaurar de um backup
settings-data-image-cache = Cache de imagens
settings-data-cache-unmeasured = Não foi possível medir o cache de imagens
settings-data-cache-size =
    { $count ->
        [one] { $size } em { $count } imagem
       *[other] { $size } em { $count } imagens
    }
settings-data-cache-empty = Sem imagens em cache
settings-data-remove-images =
    { $count ->
        [one] Remover { $count } imagem?
       *[other] Remover { $count } imagens?
    }
settings-data-files = Onde o Anibeam guarda os arquivos
settings-data-files-database = Banco de dados da biblioteca
settings-data-files-data = Dados
settings-data-files-settings = Configurações
settings-data-files-cache = Cache
settings-data-backup-filter = Backup do Anibeam (*.json)
settings-data-all-files-filter = Todos os arquivos (*)
settings-data-backing-up = Fazendo backup
settings-data-restoring = Restaurando

## SettingsLibraryTab

settings-library-title = Biblioteca
settings-library-not-scanned = Ainda não verificada
settings-library-scan-nothing-changed = Nada mudou
settings-library-scan-added = { $count } incluídas
settings-library-scan-changed = { $count } alteradas
settings-library-scan-removed = { $count } removidas
settings-library-scan-in-folder = { $folder }: { $what }
settings-library-tried-first = Tentado primeiro
settings-library-tried-second = Tentado em segundo
settings-library-tried-third = Tentado em terceiro
settings-library-tried-fourth = Tentado em quarto
settings-library-tried-nth = Tentado em { $number }º
settings-library-folders = Pastas
settings-library-rescan-started = Verificação iniciada
settings-library-load-failed = Não foi possível ler suas pastas
settings-library-scanned = Verificada { $when }
settings-library-add-a-folder = Incluir pasta
settings-library-scan-all = Verificar tudo
settings-library-scan-started = Verificação iniciada
settings-library-matching = Vínculo
settings-library-try-first = Tentar primeiro
settings-library-check-matches = Conferir os vínculos
settings-library-show-hidden = Mostrar séries ocultas
settings-library-hidden-from-airing = Ocultas em No ar agora
settings-library-hidden-from-airing-empty = Nada ainda
settings-library-show-again = Mostrar de novo
settings-hidden-airing-filter = Filtrar títulos
settings-hidden-airing-ended =
    { $count ->
        [one] Uma série que parou de passar saiu da lista
       *[other] { $count } séries que pararam de passar saíram da lista
    }
settings-library-calendar-feed = Horários em um calendário
settings-library-calendar-file = Arquivo do calendário
settings-library-path-copied = Caminho copiado
settings-library-open-folder = Abrir pasta
settings-library-notifications = Notificações
settings-library-shows = Séries
settings-library-notify-new = Avisar sobre novos episódios
settings-library-folder-added = Pasta incluída, verificando

## SettingsAppearanceTab

settings-appearance-language = Idioma
settings-appearance-title-language = Mostrar títulos em
settings-appearance-series-logos = Mostrar logos em vez de títulos
settings-appearance-logo-language = Idioma do logo
settings-appearance-logo-language-titles = Igual aos títulos
settings-appearance-logo-language-english = Inglês
settings-appearance-logo-language-japanese = Japonês
settings-appearance-fanart-key = Chave do fanart.tv
settings-appearance-fanart-key-placeholder = Chave pessoal
settings-appearance-fanart-key-saved = Chave salva
settings-appearance-fanart-key-removed = Chave removida
settings-appearance-title-language-english = Inglês
settings-appearance-language-system = Igual ao sistema ({ $language })
settings-appearance-text-smaller = Menor
settings-appearance-text-normal = Normal
settings-appearance-text-large = Grande
settings-appearance-text-larger = Maior
settings-appearance-text-largest = Máximo
settings-appearance-title = Aparência
settings-appearance-mode = Modo
settings-appearance-mode-dark = Escuro
settings-appearance-mode-light = Claro
settings-appearance-mode-system = Sistema
settings-appearance-theme-desktop = Desktop
settings-appearance-theme = Tema
settings-theme-create = Criar o seu
settings-theme-edit = Editar tema
settings-theme-name = Nome
settings-theme-default-name = Meu tema
settings-theme-background = Fundo
settings-theme-accent = Destaque
settings-theme-more = Mais cores
settings-theme-surface = Painéis
settings-theme-raised = Painéis elevados
settings-theme-lines = Linhas
settings-theme-text = Texto
settings-theme-text-dim = Texto suave
settings-theme-red = Vermelho
settings-theme-orange = Laranja
settings-theme-yellow = Amarelo
settings-theme-green = Verde
settings-theme-teal = Verde-azulado
settings-theme-blue = Azul
settings-theme-purple = Roxo
settings-theme-hue = Matiz
settings-theme-shade = Tom
settings-theme-hex = Código de cor
settings-theme-delete-ask = Excluir { $name }?
settings-theme-taken-light = { $name } já tem uma versão clara
settings-theme-taken-dark = { $name } já tem uma versão escura
settings-theme-save-failed = Não foi possível salvar o tema
settings-appearance-app-icon = Ícone do app
settings-appearance-icon-default = Padrão
settings-appearance-icon-default-name = Ícone padrão do app
settings-appearance-icon-dark = Escuro
settings-appearance-icon-dark-name = Ícone escuro do app
settings-appearance-size-motion = Tamanho e movimento
settings-appearance-text-size = Tamanho do texto
settings-appearance-density = Densidade
settings-appearance-density-compact = Compacta
settings-appearance-density-normal = Normal
settings-appearance-density-comfortable = Confortável
settings-appearance-poster-size = Tamanho do pôster
settings-appearance-poster-small = Pequeno
settings-appearance-poster-medium = Médio
settings-appearance-poster-large = Grande
settings-appearance-grid-display = Títulos
settings-appearance-grid-compact = No pôster
settings-appearance-grid-comfortable = Abaixo
settings-appearance-out-now = Estilo do "Já saiu" em No ar
settings-appearance-out-now-cards = Cards
settings-appearance-out-now-list = Lista
settings-appearance-out-now-grid = Tamanho da grade do "Já saiu"
settings-appearance-grid = { $columns } × { $rows }
settings-appearance-motion = Movimento
settings-appearance-motion-full = Completo
settings-appearance-motion-reduced = Reduzido

## FeedPage

feed-title = Feed
feed-aired = { $episode } foi ao ar { $when }
feed-downloaded = Arquivo baixado { $when }
feed-section-this-week = Esta semana
feed-section-earlier = Antes
feed-latest-out = Último lançado { $when }
feed-section-coming-soon = Em breve
feed-this-week-count = { $count } esta semana
feed-section-everything-else = Todo o resto
feed-out-this-week = { $count } lançados esta semana
feed-nothing-scheduled = Nada programado ainda.
feed-next = Próximo: { $title } em { $countdown }
feed-nothing-new = Nada novo esta semana.
feed-new-this-week =
    { $count ->
        [one] { $count } episódio novo esta semana.
       *[other] { $count } episódios novos esta semana.
    }
feed-sort-recent = Lançados recentemente
feed-sort-upcoming = Em breve
feed-failed-title = O feed não carregou
feed-empty-title = Nada aqui ainda
feed-add-folder = Incluir pasta
feed-airing-now = No ar agora

## RecommendedPage

recommended-title = Recomendados para você
recommended-ranked-minutes = Ordenado há { $minutes }m
recommended-ranked-hours = Ordenado há { $hours }h
recommended-ranked-days = Ordenado há { $days }d
recommended-scope-name = Recomendados de
recommended-scope-all = Todos
recommended-scope-library = Na biblioteca
recommended-scope-list = Na lista
recommended-ranking = Ordenando
recommended-rank-again = Ordenar de novo
recommended-no-scores-title = Dê nota a algumas séries primeiro
recommended-no-list-title = Nada para aprender ainda
recommended-never-fitted-title = Ordenando suas séries
recommended-nothing-left-title = Não sobrou nada aqui

## MoveListsSheet

move-lists-moving =
    { $count ->
        [one] Movendo 1 série para o { $site }
       *[other] Movendo { $count } séries para o { $site }
    }
move-lists-score = nota { $score }
move-lists-title = Mover sua lista para o { $site }
move-lists-head-show = Série
move-lists-head-here = Neste computador
move-lists-head-tracker = No { $site } agora
move-lists-nothing = Nada
move-lists-not-on-list = Fora da sua lista
move-lists-not-now = Agora não
move-lists-move =
    { $count ->
        [one] Mover 1 série
       *[other] Mover { $count } séries
    }

## StatsPage

stats-title = Estatísticas
stats-month-jan = Jan
stats-month-feb = Fev
stats-month-mar = Mar
stats-month-apr = Abr
stats-month-may = Mai
stats-month-jun = Jun
stats-month-jul = Jul
stats-month-aug = Ago
stats-month-sep = Set
stats-month-oct = Out
stats-month-nov = Nov
stats-month-dec = Dez
stats-nothing-yet = Nada ainda
stats-ranked-episodes =
    { $count ->
        [one] { $count } ep
       *[other] { $count } eps
    }
stats-empty-title = Nada assistido ainda
stats-open-library = Biblioteca
stats-hours-watched = horas assistidas
stats-episodes-label =
    { $count ->
        [one] episódio
       *[other] episódios
    }
stats-series-finished = séries concluídas
stats-none = Nenhum
stats-busiest-month = mês mais ativo
stats-by-month = Por mês
stats-month-hours = { $hours } h
stats-top-genres = Top gêneros
stats-top-studios = Top estúdios
stats-seasons-watched = Temporadas assistidas
stats-most-watched = Mais assistidos
stats-recap-title = Meu ano em anime
stats-recap-hours = horas
stats-recap-episodes = episódios
stats-recap-top-genre = gênero favorito
stats-save-image = Salvar como imagem
stats-save-dialog-title = Salvar o resumo
stats-save-filter-png = Imagem PNG (*.png)
stats-recap-saved = Resumo salvo
stats-recap-save-failed = Não foi possível salvar o resumo
stats-score-distribution = Distribuição de notas
stats-average-score = Média { $score }

## TrackerRow

tracker-row-connected = Conectado como { $user }, sincronizado { $when }
tracker-row-unknown-user = ?
tracker-row-never = nunca
tracker-row-waiting = Esperando você aprovar no navegador
tracker-row-not-connected = Não conectado
tracker-row-link = Conectar
tracker-row-open-again = Abrir de novo
tracker-row-open-again-tip = Abrir a página de login de novo
tracker-row-disconnect = Desconectar
tracker-row-disconnect-question = Desconectar { $name }? Seu login será removido.
tracker-row-secret-saved = Há um client secret salvo para este app.
tracker-row-remove-secret = Remover
tracker-row-secret-removed = Client secret removido
tracker-row-add-secret = Incluir client secret
tracker-row-secret-placeholder = Client secret
tracker-row-save-connect = Salvar e conectar

## RemoveSheet

remove-unsubscribe-delete = Deixar de seguir e excluir
remove-unsubscribe-torrents = Deixar de seguir e remover torrents
remove-unsubscribe = Deixar de seguir
remove-delete-files = Remover e excluir arquivos
remove-torrents =
    { $count ->
        [one] Remover o torrent
       *[other] Remover torrents
    }
remove-also-torrents =
    { $count ->
        [one] Remover também o torrent
       *[other] Remover também os { $count } torrents
    }
remove-also-torrents-keep-files =
    { $count ->
        [one] Remover também o torrent e manter os arquivos
       *[other] Remover também os { $count } torrents e manter os arquivos
    }
remove-also-trash = Mover também { $where } para a lixeira
remove-files-default-where = o que os torrents baixaram

## NotesSheet

notes-title = Notas
notes-placeholder = Onde você parou, quem recomendou, qual release baixar
notes-over-limit = { $count } caracteres acima do limite

## RecommendationCard

recommendation-card-available = Disponível
recommendation-card-open-library = Abrir { $title } na sua biblioteca
recommendation-card-open-anilist = Abrir { $title } no AniList

## SearchField

search-field-placeholder = Buscar títulos ou pastas
search-field-hint = / ou Ctrl+K
search-field-clear = Limpar a busca

## RecommendedHover

recommended-hover-anilist-score = AniList { $score }
recommended-hover-forecast = { $percent }%
recommended-hover-hidden-tags =
    { $count ->
        [one] Corresponde a uma tag oculta de que você gosta
       *[other] Corresponde a { $count } tags ocultas de que você gosta
    }
recommended-hover-because = Porque você assistiu

## PersonCard

person-card-unknown = Desconhecido
person-card-role-main = Principal
person-card-role-supporting = Coadjuvante
person-card-role-background = Figurante
person-card-the-character = o personagem
person-card-open = Abrir { $name } no AniList

## StatusDot

status-dot-on-list = Na sua lista: { $status }

## TrackerNudge

tracker-nudge-title = Marque episódios na sua lista de anime enquanto assiste
tracker-nudge-connect-anilist = Conectar AniList
tracker-nudge-connect-mal = Conectar MyAnimeList
tracker-nudge-not-now = Agora não

## RecommendedCard

recommended-card-spoken = { $title }, { $percent } por cento para você
recommended-card-forecast = { $percent }%
recommended-card-in-library = Na biblioteca

## InlineConfirm

inline-confirm-keep = Manter

## Tokens

tokens-cube-watched-tracked = Assistido, registrado online
    .inline = assistido, registrado online
tokens-cube-watched-here = Assistido aqui, ainda não registrado
    .inline = assistido aqui, ainda não registrado
tokens-cube-on-disk = No disco
    .inline = no disco
tokens-cube-downloading = Baixando
    .inline = baixando
tokens-cube-missing = Faltando
    .inline = faltando
tokens-cube-error = Erro
    .inline = erro
tokens-cube-not-downloaded = Não baixado
    .inline = não baixado
tokens-cube-not-aired = Ainda não exibido
    .inline = ainda não exibido
tokens-cube-available = Disponível
    .inline = disponível
tokens-cube-picked = Escolhido para baixar
    .inline = escolhido para baixar
tokens-cube-already-on-disk = Já no disco
    .inline = já no disco
tokens-cube-no-release = Sem release
    .inline = sem release

## Card

card-not-interested = Sem interesse
card-no-poster = Sem pôster
card-tag-new = Novo
card-tag-downloading = Baixando
card-tag-hidden = Oculto
place-on-host = Em { $device }
place-also-on-host = Também em { $device }
place-on-hosts =
    { $count ->
        [one] Em { $count } computador
       *[other] Em { $count } computadores
    }
place-also-on-hosts =
    { $count ->
        [one] Também em { $count } computador
       *[other] Também em { $count } computadores
    }
downloads-target = Baixar em
downloads-target-here = Este dispositivo
frame-send-to-host = Enviar para { $device }
frame-sending-to-host = Enviando para { $device }
frame-sent-to-host = { $device } tem seu progresso
frame-sent-to-host-copied = { $device } tem o episódio e seu progresso
send-to-host-title = Enviar { $episode } para { $device }
send-to-host-progress = Seu progresso
send-to-host-copy = Copiar o arquivo
send-to-host-send = Enviar
card-watched-of = { $watched } de { $total }
card-watched-of-estimate = { $watched } de { $total }+
card-watched = { $watched } assistidos
card-files =
    { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }
card-predicted = previsto { $time }
card-countdown-days = { $days } d { $hours } h
card-countdown-hours = { $hours } h { $minutes } min
card-countdown-minutes = { $minutes } min
card-season-span = T{ $season } { $span }
card-episode-next = Próximo: episódio { $number }

## PagePlaceholder

page-placeholder-coming-soon = Em breve

## ErrorLine

error-line-hide-details = Ocultar detalhes
error-line-details = Detalhes
error-line-details-tip = Mostrar o que deu errado, palavra por palavra, e copiar
error-line-copied = Copiado.

## Readouts (apps/desktop/src/format.rs): horários, contagens regressivas e durações

fmt-just-now = agora mesmo
fmt-now = agora
fmt-ago = há { $span }
fmt-in = em { $span }
fmt-seconds-short = { $n } s
fmt-minutes-short = { $n } min
fmt-hours-short = { $n } h
fmt-days-short = { $n } d
fmt-months-short = { $n ->
    [one] { $n } mês
   *[other] { $n } meses
}
fmt-years-short = { $n } a
fmt-years-months-short = { $years } a { $months } m
fmt-countdown-days = { $d } d { $h } h { $m } min
fmt-countdown-hours = { $h } h { $m } min
fmt-countdown-days-seconds = { $d } d { $h } h { $m } min { $s } s
fmt-countdown-hours-seconds = { $h } h { $m } min { $s } s
fmt-countdown-minutes-seconds = { $m } min { $s } s
fmt-runtime-minutes = { $m } min
fmt-runtime-hours = { $h } h
fmt-runtime-hours-minutes = { $h } h { $m } min
fmt-episode = Episódio
fmt-size-b = { $size } B
fmt-size-kb = { $size } KB
fmt-size-mb = { $size } MB
fmt-size-gb = { $size } GB
fmt-size-tb = { $size } TB
fmt-episode-span = Episódios { $first } a { $through }

## apps/desktop/src/problem.rs: cada erro de chamada em palavras simples, o que houve e o que fazer

problem-report = Tente de novo. Se continuar acontecendo, relate pelo log de atividade.
problem-try-later = Tente de novo mais tarde.
problem-torrent-unreachable = O cliente de torrent não respondeu.
problem-torrent-unauthorized = O cliente de torrent recusou o login.
problem-torrent-not-running = O cliente de torrent não está rodando.
problem-torrent-missing = O cliente de torrent não está instalado.
problem-torrent-failed = O cliente de torrent não conseguiu fazer isso.
problem-downloads-unreachable-next = Confira se ele está rodando e se o endereço está certo em Configurações > Downloads.
problem-downloads-unauthorized-next = Confira o usuário e a senha em Configurações > Downloads.
problem-downloads-not-running-next = Inicie-o em Configurações > Downloads.
problem-downloads-missing-next = Abra Configurações > Downloads para configurá-lo.
problem-trash = O { -app-name } não conseguiu mover os arquivos para a lixeira.
problem-trash-next = Confira se os arquivos são seus e se o disco não é somente leitura.
problem-source-list = Essa lista de fontes não funcionou.
problem-source-list-next = Confira o endereço dela em Configurações > Downloads > Listas de fontes.
problem-remote-unreachable = { $name } não respondeu.
problem-remote-unreachable-next = O site pode estar fora do ar. Tente de novo mais tarde, ou busque em outra fonte.
problem-remote-unauthorized = { $name } recusou a chave.
problem-remote-unauthorized-next = Atualize a chave dela em Configurações > Downloads > Listas de fontes.
problem-remote-failed = { $name } não conseguiu fazer isso.
problem-remote-failed-next = Tente de novo mais tarde, ou busque em outra fonte.
problem-provider-sign-in = O { $name } recusou o login do { -app-name }.
problem-provider-sign-in-next = Reconecte em Configurações > Contas.
problem-provider-turned-away = O { $name } negou acesso ao { -app-name }.
problem-provider-busy = O { $name } está ocupado agora.
problem-provider-busy-next = Espere um minuto e tente de novo.
problem-provider-no-answer = O { $name } não respondeu.
problem-provider-no-answer-next = Confira sua conexão com a internet e tente de novo.
problem-provider-trouble = O { $name } está com problemas agora.
problem-provider-trouble-next = Tente de novo em alguns minutos.
problem-provider-rejected = O { $name } não aceitou isso.
problem-not-found = O { -app-name } não encontrou mais isso.
problem-not-found-next = Pode ter sido removido. Tente recarregar a página.
problem-invalid-next = Confira e tente de novo.
problem-unavailable = Essa pasta não pode ser acessada agora.
problem-unavailable-next = Conecte o disco dela ou confira a pasta em Configurações > Biblioteca.
problem-not-connected = { $tracker } não está conectado.
problem-not-connected-next = Conecte em Configurações > Contas.
problem-io = O { -app-name } não conseguiu ler ou gravar um arquivo.
problem-io-next = Confira se o disco tem espaço e se a pasta é sua, e tente de novo.
problem-storage = O { -app-name } não conseguiu salvar sua biblioteca.
problem-storage-next = Confira se o disco tem espaço e tente de novo.
problem-keyring = O chaveiro de senhas do sistema não respondeu.
problem-keyring-next = Desbloqueie o chaveiro do desktop e tente de novo.
problem-unsupported = O { -app-name } ainda não faz isso aqui.
problem-version = Este backup vem de um { -app-name } mais novo.
problem-version-next = Atualize o { -app-name } em Configurações > Sobre e importe de novo.
problem-internal = Algo deu errado dentro do { -app-name }.
problem-downloading-next = Ele toca quando o download terminar.
problem-refused-hidden = Essa série está oculta.
problem-refused-hidden-next = Mostre-a de novo pela página dela primeiro.
problem-refused-no-match = Essa série ainda não tem vínculo.
problem-refused-no-match-next = Vincule em Info da série primeiro.
problem-refused-not-newer = Sua lista já passou deste episódio.
problem-refused-extra = Esse arquivo é um extra, não um episódio.
problem-refused-unmatched = Esse arquivo não está ligado a um episódio.
problem-refused-unmatched-next = Corrija pela página da série, em Correções.
problem-refused-on-disk = Esse arquivo está só neste computador.

## apps/desktop/src/library_view.rs: os títulos das seções da biblioteca e o fato embaixo de cada uma
## (Abandonado, Em pausa e Assistindo reutilizam status-* do core.ftl)

library-view-airing = No ar
library-view-no-date = Sem data
library-view-type-tv = TV
library-view-type-movies = Filmes
library-view-type-extras = OVA, ONA e especiais
library-view-type-music = Música
library-view-type-unknown = Desconhecido
library-view-no-genre = Sem vínculo
library-view-state-caught-up = Em dia
library-view-state-in-progress = Em andamento
library-view-state-not-started = Não iniciadas
library-view-next-episode = Próximo episódio em { $span }
library-view-in-progress = { $count } em andamento
library-view-not-started = { $count } não iniciadas
library-view-all-watched = Tudo assistido
library-view-on-disk =
    { $count ->
        [one] { $count } episódio
       *[other] { $count } episódios
    } no disco
library-view-dropped-on-disk =
    { $count ->
        [one] { $count } arquivo ainda
       *[other] { $count } arquivos ainda
    } no disco

## apps/desktop/src/dbus/notify.rs: a notificação de desktop para um episódio novo
## (o botão Abrir reutiliza action-open do core.ftl)

notify-episode-out = Saiu o episódio { $episode } de { $title }
notify-click-open = Clique para abrir no { -app-name }
notify-click-get = Clique para baixar os episódios no { -app-name }
notify-get-episodes = Baixar episódios

## apps/desktop/src/nowplaying.rs: a segunda linha de um widget de mídia enquanto um episódio toca

now-playing-show-episode = { $show }, { $episode }

## apps/desktop/src/dbus/inhibit.rs: por que a tela fica ligada, como o painel de energia mostra

inhibit-reason = Reproduzindo um episódio

## apps/desktop/src/bridge/door.rs: por que um valor enviado por uma página não pode ser usado

door-not-a-choice = { $value } não é uma opção válida
door-tokens-op-empty = uma op tokens precisa de tokens
door-not-a-refine-op = { $value } não é uma op de refinamento
door-limit-too-low = precisa ser pelo menos 1, veio { $limit }
door-not-a-torrent-action = { $value } não é uma ação de torrent

## apps/desktop/src/bridge/shell.rs: a pasta inicial da primeira execução e o aviso de atualização

shell-starter-folder-failed = Não foi possível criar { $folder }: { $error }
shell-update-gone = O { -app-name } { $version } não está mais disponível
privacy-show-content = Mostrar conteúdo
privacy-blurred-content = Conteúdo oculto, clique para mostrar
settings-privacy-title = Privacidade
settings-privacy-mode = Desfocar dados pessoais
settings-find-privacy =
    .words = privacidade modo streamer desfocar ocultar dados pessoais email nome tailscale dispositivos ip mac endereço caminho gravar
downloads-chip-client-private = Conectado
frame-about-episode = Sobre o episódio
frame-about-file = Sobre o arquivo
frame-about-film = Sobre o filme
about-episode-title = Título
about-episode-file-name = Nome do arquivo
about-episode-folder = Pasta
about-episode-size = Tamanho
about-episode-season = Temporada
about-episode-no-season = Nenhuma
about-episode-episode = Episódio
about-episode-extra = Extra
about-episode-torrent = Torrent
settings-privacy-off = Visível
settings-privacy-on = Desfocado

## Watch together (#846)

onboarding-step-together = Assistir juntos
onboarding-step-host = Host
onboarding-title-together = Assista com amigos
onboarding-title-host = Assista nos seus outros dispositivos
onboarding-body-together = Crie uma sala no player e compartilhe o código. Cada um reproduz a própria cópia do episódio, enquanto reproduzir, pausar e pular ficam sincronizados.
onboarding-ready-together = Assistir juntos
onboarding-ready-host = Host
onboarding-ready-host-on =
    { $count ->
        [0] Hospedando, ainda sem outros dispositivos
        [one] { $count } dispositivo pode assistir
       *[other] { $count } dispositivos podem assistir
    }
onboarding-ready-host-pill = Ativo
tour-home-title = Início
tour-home-body = Seu ponto de partida. Continue de onde parou e veja sua biblioteca de relance.
tour-open-library-title = Abra sua Biblioteca
tour-open-library-body = Clique em Biblioteca na barra esquerda para explorar tudo nas suas pastas.
tour-library-tools-title = Filtrar e ordenar
tour-library-tools-body = Busque na sua biblioteca, filtre por status ou ordene por título, nota e atividade recente.
tour-open-airing-title = Veja No ar agora
tour-open-airing-body = Clique em No ar na barra esquerda para ver a programação desta temporada.
tour-airing-title = No ar nesta temporada
tour-airing-body = Explore séries no ar, próximos episódios e escolha séries para seguir.
tour-open-downloads-title = Abra Downloads
tour-open-downloads-body = Clique em Downloads na barra esquerda para gerenciar buscas e inscrições.
tour-downloads-title = Downloads
tour-downloads-body = Busque nas suas fontes, siga séries no ar para downloads automáticos e acompanhe transferências ativas.
tour-together-title = Assistir juntos
tour-together-body = Crie ou entre em uma sala sincronizada de Assistir juntos com amigos quando quiser.
tour-open-settings-title = Abra Configurações
tour-open-settings-body = Clique em Configurações na base da barra para deixar o Anibeam do seu jeito.
tour-settings-appearance-title = Aparência
tour-settings-appearance-body = Escolha seu tema, modo escuro ou claro, densidade do layout e idioma.
tour-settings-library-title = Pastas da biblioteca
tour-settings-library-body = Inclua ou remova pastas de anime e controle como sua biblioteca é verificada.
tour-settings-tracking-title = Acompanhamento
tour-settings-tracking-body = Conecte AniList ou MyAnimeList para sincronizar episódios assistidos automaticamente.
tour-settings-plugins-title = Plugins
tour-settings-plugins-body = Amplie o Anibeam com plugins opcionais quando quiser. Tudo pronto para explorar.
tour-click-hint = Clique no botão destacado (ou aperte Próximo)
tour-skip = Pular tour
tour-next = Próximo
tour-done = Entendi
settings-about-tour = Tour guiado
settings-about-run-tour = Fazer o tour
onboarding-together-you = Você
onboarding-together-code = Código da sala
onboarding-together-episode = Sua série, Episódio 3
onboarding-together-friend-1 = Sam
onboarding-together-friend-2 = Robin
onboarding-together-name = Seu nome nas salas
onboarding-together-in-sync = Sincronizado
onboarding-host-this-computer = Este computador
onboarding-host-sharing = Compartilhando pelo Tailscale
onboarding-host-sample-phone = Celular
onboarding-host-sample-laptop = Notebook
onboarding-host-get-tailscale = Baixar Tailscale
rail-room = Assistir juntos (Ctrl+J)
rail-room-in = Em uma sala de assistir juntos (Ctrl+J)
rail-join-room = Entrar na sala
rail-in-room = Na sala
rail-support = Apoiar o Anibeam
rail-support-github-sponsors = GitHub Sponsors
rail-support-kofi = Ko-fi
rail-support-patreon = Patreon
player-chrome-watch-together = Assistir juntos
player-chrome-room = Sala, { $count ->
    [one] 1 pessoa
   *[other] { $count } pessoas
}
player-chrome-back = Voltar
player-chrome-previous = Episódio anterior
player-chrome-no-previous = Sem episódio anterior
player-chrome-no-next = Sem próximo episódio
player-chrome-play = Reproduzir
player-chrome-pause = Pausar
player-chrome-next = Próximo episódio
player-chrome-mute = Silenciar
player-chrome-unmute = Ativar som
player-chrome-more = Mais
room-name-empty = Digite o nome que os outros na sala vão ver.
room-name-bad = Esse nome não funciona. Use de 1 a 32 caracteres.
room-error-not-found = Nenhuma sala tem esse código. Confira com quem enviou; a sala pode ter sido fechada.
room-error-full = Essa sala está cheia. As salas comportam 10 pessoas.
room-error-unreachable = Não foi possível alcançar o servidor de salas. Confira sua conexão e tente de novo.
room-error-refused = O servidor de salas recusou o pedido. Tente de novo em um minuto.
room-error-proto = Essa sala usa uma versão mais nova do Assistir juntos. Atualize o { -app-name } para entrar.
room-error-not-in-room = Você não está mais nessa sala. Crie ou entre em uma de novo.
room-error-bad-code = Um código de sala tem 6 letras e dígitos, como K7QM2X.
room-error-bad-relay = O servidor de salas em Configurações > Reprodução não é um endereço web válido. Corrija lá e tente de novo.
room-error-cannot-fetch = O anfitrião não pode compartilhar este episódio agora. Tente de novo quando ele voltar à sala.
room-error-needs-episode = Esse servidor de salas precisa de um episódio para criar uma sala. Crie-a pelo player.
room-error-not-host = Só o anfitrião pode mudar quem controla a reprodução.
room-panel-title = Assistir juntos
room-panel-close = Fechar
room-panel-reconnecting = Reconectando
room-panel-name-label = Seu nome nas salas
room-panel-name-placeholder = Seu nome
room-panel-name-start = Criar a sala
room-panel-name-join = Entrar na sala
room-panel-start = Criar uma sala
room-panel-join-label = Código da sala
room-panel-join = Entrar
room-panel-code-label = Código da sala
room-panel-show-code = Mostrar código da sala
room-panel-hide-code = Ocultar código da sala
room-panel-copy = Copiar link
room-panel-copy-code = Copiar código da sala
room-panel-qr-plain = Mostrar código QR simples
room-panel-qr-soft = Mostrar código QR estilizado
room-panel-link-copied = Link da sala copiado
room-panel-code-copied = Código da sala copiado
room-panel-watching = { $series }, { $episode }
room-panel-open-episode = Abrir o episódio
room-panel-people = { $count ->
    [one] 1 pessoa
   *[other] { $count } pessoas
}
room-panel-host = Anfitrião
room-panel-you = Você
room-panel-ready = Pronto
room-panel-opening = Abrindo
room-panel-missing = Não tem
room-panel-offset = Seu ajuste
room-panel-offset-earlier = Meio segundo antes
room-panel-offset-later = Meio segundo depois
room-panel-seconds = { $value } s
room-panel-suggested = As aberturas sugerem { $offset }
room-panel-use-suggested = Usar
room-panel-leave = Sair da sala
room-panel-paste = Colar e entrar
room-panel-paste-none = Sem código ou link da sala
room-panel-edit-name = Mudar seu nome
room-panel-leave-question = Se você sair e voltar, não será mais o anfitrião
room-panel-leave-confirm = Sair
room-panel-leave-stay = Ficar
room-panel-remove = Remover da sala
room-panel-remove-question = Remover { $name }?
room-panel-get-media = Obter episódio
room-panel-downloading = Baixando
room-panel-asking = Pedindo ao anfitrião
room-panel-searching = Procurando
room-panel-failed = Não foi possível
room-panel-percent = { $percent }%
room-panel-left = faltam { $time }
room-panel-route-swarm = Torrent do anfitrião
room-panel-route-sources = Fontes próprias
room-panel-route-seed = Seed do anfitrião
room-panel-speed = { $speed }/s
room-panel-speed-left = { $speed }, { $left }
room-panel-peers =
    { $count ->
        [one] { $count } peer, { $seeds } semeando
       *[other] { $count } peers, { $seeds } semeando
    }
room-panel-nothing-picked = Nada selecionado ainda
room-panel-this-episode = Este episódio
room-panel-whole-show = A série inteira
room-panel-next-one = E o próximo
room-panel-next-three = E os próximos três
room-panel-after-this = E todos depois deste
room-panel-more-episodes = Mais episódios
room-panel-next-one-later = Próximo episódio
room-panel-next-three-later = Próximos três
room-panel-after-this-later = Todos depois deste
# The host's ready gate (#922): how many in the room have the episode open
room-gate-ready = { $ready } de { $total } prontos, { $percent }%
room-gate-start = Começar mesmo assim
room-gate-wait = Esperar todos
room-gate-waiting = Esperando todos
player-room-speed = A velocidade segue a sala
player-room-detach = Deixar de seguir a sala
player-room-resync = Ressincronizar
player-room-host-controls = Só o anfitrião controla a reprodução. Você está por conta própria até ressincronizar.
settings-find-room-name =
    .words = assistir juntos sala nome amigos
settings-find-room-relay =
    .words = assistir juntos sala relay servidor
key-help-key-ctrl-j = Ctrl+J
key-help-room = Assistir juntos
settings-playback-together = Assistir juntos
settings-playback-room-name = Seu nome nas salas de assistir juntos
settings-playback-room-name-placeholder = Seu nome
settings-playback-room-relay = Servidor de salas

## Pairing (#557)
pair-ask-wants = { $name } quer parear
pair-ask-trust = Confiar
pair-ask-refuse = Recusar
pair-ask-waiting = Aguardando { $name }. Toque em Confiar lá.
pair-ask-paired = Pareado com { $name }
settings-paired-title = Dispositivos pareados
settings-paired-none = Nenhum dispositivo pareado ainda
settings-paired-since = Pareado desde { $date }
settings-paired-unpair = Desparear
onboarding-step-devices = Seus dispositivos
onboarding-title-devices = Assista no celular
onboarding-devices-payoff = Toda a sua biblioteca no celular, tocando direto deste computador
onboarding-devices-paired = Pareado com { $name }
onboarding-devices-share = Compartilhar com meus dispositivos
onboarding-devices-step-open = No celular, abra o Anibeam e vá em Mais, depois em Computador.
onboarding-devices-step-pair = Digite lá o endereço deste computador e toque em Parear.
onboarding-devices-step-trust = Confira se os dois mostram o mesmo código e toque em Confiar nos dois.
onboarding-devices-your-phone = Seu celular
onboarding-ready-devices = Seus dispositivos
onboarding-ready-devices-as = Pareado com { $name }.
# Experimental section: profiles (#1785)
settings-section-experimental = Experimental
settings-about-experimental = Recursos experimentais
settings-experimental-profiles = Perfis
settings-experimental-profile-devices =
    { $count ->
        [0] Nenhum dispositivo
        [one] { $count } dispositivo
       *[other] { $count } dispositivos
    }
settings-experimental-profile-no-trackers = Sem trackers
settings-experimental-owner = Este computador pertence a
settings-experimental-owner-nobody = Ninguém selecionado
settings-find-experimental =
    .words = experimental perfis pessoas

usage-bar-legend = { $label } { $value }
