#!/usr/bin/env bash
# Installs Smidvi on a Linux computer or server, one question at a time.
#
#   curl -fsSL https://raw.githubusercontent.com/Muirvik/smidvi/main/install.sh | bash
#
# or, from a copy of the source:  ./install.sh
# Afterwards the same program is there as `smidvi` (status, update, backup, uninstall).
# Everything lives in ~/.local/share/smidvi-server and in Docker volumes that start with "smidvi".
set -euo pipefail

REPO=${SMIDVI_REPO:-Muirvik/smidvi}
DOWNLOADS=${SMIDVI_DOWNLOADS:-https://github.com/$REPO/releases/latest/download}
SOURCE=${SMIDVI_SOURCE:-https://github.com/$REPO/archive/refs/heads/main.tar.gz}
BASE=${SMIDVI_DIR:-$HOME/.local/share/smidvi-server}
if [ -z "${SMIDVI_DIR:-}" ] && { [ "$(basename "$0")" = smidvi ] || [ "$(basename "$0")" = smidvi-server ]; } && [ -L "$0" ]; then
  BASE=$(dirname "$(dirname "$(readlink -f "$0")")")
fi
UNIT=smidvi-server.service
UNITS=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user

# ---- words ----------------------------------------------------------------

LANGUAGE=en
# Paired source strings followed by German, French and Spanish. No eval.
t() {
  case "$LANGUAGE" in
    nl) printf '%s' "$1" ;;
    de) printf '%s' "${3:-$2}" ;;
    fr) printf '%s' "${4:-$2}" ;;
    es) printf '%s' "${5:-$2}" ;;
    *) printf '%s' "$2" ;;
  esac
}
bold='' plain='' red=''
if [ -t 1 ]; then bold=$'\e[1m' plain=$'\e[0m' red=$'\e[31m'; fi
say() { printf '%s\n' "$(t "$@")"; }
head_() { printf '\n%s%s%s\n' "$bold" "$(t "$@")" "$plain"; }
die() { printf '\n%s%s%s\n' "$red" "$(t "$@")" "$plain" >&2; exit 1; }

usage() {
  say "Gebruik: smidvi status                   draait Smidvi, en op welk adres
        smidvi link                      het adres, en de startlink zolang er geen eigenaar is
        smidvi start | stop
        smidvi backup                    kopie van je gegevens maken
        smidvi update                    nieuwste versie, met vooraf een kopie
        smidvi uninstall                 kies bewaren, alles wissen of stoppen
        smidvi uninstall --erase-data    ook alle gegevens wissen
        install.sh [keuzes]              nieuw installeren, met vragen

Keuzes, voor installeren zonder vragen:
  --fresh                    stop als er oude gegevens zijn, neem niets over
  --yes                      geen vragen, wat je niet noemt krijgt de aanbevolen keuze
  --place pc|server          alleen op deze computer, of ook vanaf andere apparaten
  --rights shielded|full     elke AI een eigen afgeschermde computer, of volledige rechten
  --reach domain|proxy|home  eigen webadres met https, eigen proxy, of alleen het thuisnetwerk
  --domain NAAM              webadres, bij domain en proxy
  --bind IP  --proxy IP      bij proxy: waar Smidvi luistert en waar de proxy staat (of: --proxy here)
  --port NUMMER              standaard 8790
  --programs yes|no          bij volledige rechten: ontbrekende AI-programma's installeren
  --lang nl|en|de|fr|es" "Usage: smidvi status                    is Smidvi running, and at which address
       smidvi link                       the address, and the start link while there is no owner
       smidvi start | stop
       smidvi backup                     make a copy of your data
       smidvi update                     newest version, with a copy made first
       smidvi uninstall                  choose keep, erase or cancel
       smidvi uninstall --erase-data     erase all data too
       install.sh [choices]              fresh install, with questions

Choices, to install without questions:
  --fresh                    stop if old data exists, skip migration
  --yes                      no questions, anything you leave out gets the recommended choice
  --place pc|server          only on this computer, or from other devices too
  --rights shielded|full     a shielded computer for each AI, or full rights
  --reach domain|proxy|home  own web address with https, own proxy, or only the home network
  --domain NAME              web address, with domain and proxy
  --bind IP  --proxy IP      with proxy: where Smidvi listens and where the proxy is (or: --proxy here)
  --port NUMBER              8790 unless you say otherwise
  --programs yes|no          with full rights: install missing AI programs
  --lang nl|en|de|fr|es" \
      "Verwendung:
  smidvi status                   Status und Adresse
  smidvi link                     Adresse und Einrichtungslink
  smidvi start | stop             Starten oder stoppen
  smidvi backup                   Datensicherung erstellen
  smidvi update                   Aktualisieren mit Sicherung
  smidvi uninstall                Daten behalten, löschen oder abbrechen
  smidvi uninstall --erase-data   Alle Daten löschen
  install.sh                      Interaktive Installation
  --fresh                         Ohne Migration, bei vorhandenen Daten stoppen
  --yes                           Empfohlene Antworten verwenden
  --place pc|server               Nur hier oder auch auf anderen Geräten
  --rights shielded|full          Abgeschirmt in Docker oder volle Rechte
  --reach domain|proxy|home       HTTPS, Proxy oder Heimnetz
  --domain NAME                   Webadresse
  --bind IP --proxy IP            Bindeadresse und Proxy-IP
  --port NUMBER                   Port, Standard 8790
  --programs yes|no               Fehlende KI-Programme installieren
  --lang nl|en|de|fr|es           Sprache" \
      "Utilisation :
  smidvi status                   État et adresse
  smidvi link                     Adresse et lien de configuration
  smidvi start | stop             Démarrer ou arrêter
  smidvi backup                   Sauvegarder les données
  smidvi update                   Mettre à jour après sauvegarde
  smidvi uninstall                Conserver, supprimer ou annuler
  smidvi uninstall --erase-data   Supprimer toutes les données
  install.sh                      Installation interactive
  --fresh                         Sans migration, arrêt si des données existent
  --yes                           Utiliser les choix recommandés
  --place pc|server               Cet ordinateur ou aussi d’autres appareils
  --rights shielded|full          Isolé dans Docker ou droits complets
  --reach domain|proxy|home       HTTPS, proxy ou réseau local
  --domain NAME                   Adresse web
  --bind IP --proxy IP            Adresse d’écoute et IP du proxy
  --port NUMBER                   Port, 8790 par défaut
  --programs yes|no               Installer les programmes IA manquants
  --lang nl|en|de|fr|es           Langue" \
      "Uso:
  smidvi status                   Estado y dirección
  smidvi link                     Dirección y enlace de configuración
  smidvi start | stop             Iniciar o detener
  smidvi backup                   Crear una copia de seguridad
  smidvi update                   Actualizar con copia previa
  smidvi uninstall                Conservar, borrar o cancelar
  smidvi uninstall --erase-data   Borrar todos los datos
  install.sh                      Instalación interactiva
  --fresh                         Sin migración, parar si hay datos
  --yes                           Usar las opciones recomendadas
  --place pc|server               Este ordenador o también otros dispositivos
  --rights shielded|full          Aislado en Docker o permisos completos
  --reach domain|proxy|home       HTTPS, proxy o red local
  --domain NAME                   Dirección web
  --bind IP --proxy IP            Dirección de escucha e IP del proxy
  --port NUMBER                   Puerto, por defecto 8790
  --programs yes|no               Instalar los programas de IA que falten
  --lang nl|en|de|fr|es           Idioma"
}

# ---- questions ------------------------------------------------------------

YES=0 FRESH=0
# With `curl | bash` the script itself is the input, so the keyboard is /dev/tty.
if [ "$YES" = 0 ] && ! { : </dev/tty; } 2>/dev/null; then NO_KEYBOARD=1; else NO_KEYBOARD=0; fi

need_keyboard() {
  [ "$NO_KEYBOARD" = 0 ] || die "Er is geen toetsenbord om vragen te beantwoorden. Geef --yes en je keuzes mee, zie --help." \
    "There is no keyboard to answer questions. Pass --yes and your choices, see --help." \
      "Es gibt keine Tastatur, um Fragen zu beantworten. Gib --yes und deine Optionen mit, siehe --help." \
      "Aucun clavier pour répondre aux questions. Ajoutez --yes et vos choix, voir --help." \
      "No hay teclado para responder preguntas. Añade --yes y tus opciones, consulta --help."
}

# pick VARIABLE "question" "value|text" ...: the first one is the recommended choice.
pick() {
  local var=$1 question=$2 n=0 answer; shift 2
  [ -z "${!var:-}" ] || return 0
  if [ "$YES" = 1 ]; then printf -v "$var" '%s' "${1%%|*}"; return 0; fi
  need_keyboard
  printf '\n%s%s%s\n' "$bold" "$question" "$plain"
  local option
  for option in "$@"; do n=$((n + 1)); printf '  %s. %s\n' "$n" "${option#*|}"; done
  while :; do
    printf '%s [1] ' "$(t "Je keuze" "Your choice" \
      "Deine Auswahl" \
      "Votre choix" \
      "Tu elección")"
    read -r answer </dev/tty || die "Gestopt." "Stopped." \
      "Abgebrochen." \
      "Arrêté." \
      "Detenido."
    answer=${answer:-1}
    if [[ $answer =~ ^[0-9]$ ]] && [ "$answer" -ge 1 ] && [ "$answer" -le "$n" ]; then
      option=${!answer}
      printf -v "$var" '%s' "${option%%|*}"
      return 0
    fi
    say "Typ een nummer van 1 tot $n." "Type a number from 1 to $n." \
      "Gib eine Zahl von 1 bis $n ein." \
      "Saisissez un nombre de 1 à $n." \
      "Escribe un número del 1 al $n."
  done
}

# fill VARIABLE "question" "default" check_function
fill() {
  local var=$1 question=$2 standard=$3 check=$4 answer
  if [ -n "${!var:-}" ]; then
    "$check" "${!var}" || die "Dit klopt niet: ${!var}" "This is not right: ${!var}" \
      "Das stimmt nicht: ${!var}" \
      "Ce n’est pas correct : ${!var}" \
      "Esto no es correcto: ${!var}"
    return 0
  fi
  if [ "$YES" = 1 ]; then
    [ -n "$standard" ] || die "Er ontbreekt een keuze: $question Zie --help." "A choice is missing: $question See --help." \
      "Es fehlt eine Auswahl: $question Siehe --help." \
      "Il manque un choix : $question Voir --help." \
      "Falta una opción: $question Consulta --help."
    printf -v "$var" '%s' "$standard"
    return 0
  fi
  need_keyboard
  while :; do
    printf '\n%s%s%s%s ' "$bold" "$question" "$plain" "${standard:+ [$standard]}"
    read -r answer </dev/tty || die "Gestopt." "Stopped." \
      "Abgebrochen." \
      "Arrêté." \
      "Detenido."
    answer=${answer:-$standard}
    if [ -n "$answer" ] && "$check" "$answer"; then printf -v "$var" '%s' "$answer"; return 0; fi
    say "Dat klopt niet, probeer het nog eens." "That is not right, please try again." \
      "Das stimmt nicht, versuche es noch einmal." \
      "Ce n’est pas correct, réessayez." \
      "Eso no es correcto, inténtalo de nuevo."
  done
}

agree() {
  local answer
  [ "$YES" = 0 ] || return 0
  need_keyboard
  printf '\n%s [%s] ' "$(t "$@")" "$(t "J/n" "Y/n" \
      "J/n" \
      "O/n" \
      "S/n")"
  read -r answer </dev/tty || return 1
  case "$LANGUAGE:$answer" in *:|fr:[oO]*|es:[sS]*|de:[jJ]*|nl:[jJyY]*|en:[jJyY]*) return 0 ;; *) return 1 ;; esac
}

is_ip() {
  local octet
  [[ $1 =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]] || return 1
  for octet in ${1//./ }; do
    [[ $octet = 0 || $octet != 0* ]] && (( 10#$octet <= 255 )) || return 1
  done
}
check_project() {
  [[ $PROJECT =~ ^[a-z0-9][a-z0-9_-]*$ ]] || die "Ongeldige Docker-projectnaam." "Invalid Docker project name." \
      "Ungültiger Docker-Projektname." \
      "Nom de projet Docker non valide." \
      "Nombre de proyecto de Docker no válido."
}
is_proxy() { [ "$1" = here ] || is_ip "$1"; }
is_free_port() { [[ $1 =~ ^[0-9]+$ ]] && [ "$1" -ge 1024 ] && [ "$1" -le 65535 ] && ! port_used "$1"; }
is_domain() { [[ $1 =~ ^([a-zA-Z0-9]([a-zA-Z0-9-]*[a-zA-Z0-9])?\.)+[a-zA-Z0-9-]{2,}$ ]] && ! is_ip "$1"; }
one_of() { local v=$1; shift; local x; for x in "$@"; do [ "$v" != "$x" ] || return 0; done; return 1; }

# ---- this computer --------------------------------------------------------

have() { command -v "$1" >/dev/null 2>&1; }
port_used() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null || { have ss && [ -n "$(ss -Hltn "sport = :$1" 2>/dev/null)" ]; }; }
own_ip() {
  local ip
  ip=$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -1) || true
  [ -n "$ip" ] || ip=$(hostname -I 2>/dev/null | awk '{print $1}') || true
  printf '%s' "${ip:-127.0.0.1}"
}
own_zone() {
  local zone
  zone=$(timedatectl show -p Timezone --value 2>/dev/null || true)
  [ -n "$zone" ] || zone=$(cat /etc/timezone 2>/dev/null || true)
  [ -n "$zone" ] || zone=$(readlink -f /etc/localtime 2>/dev/null | sed -n 's|.*/zoneinfo/||p' || true)
  [[ $zone =~ ^[A-Za-z0-9_+/-]+$ ]] && printf '%s' "$zone" || printf 'Etc/UTC'
}
as_root() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }

DOCKER=()
docker_ready() {
  have docker || return 1
  if docker info >/dev/null 2>&1; then DOCKER=(docker); return 0; fi
  # Not in the docker group: ask for it with sudo, as you would do by hand.
  if [ "$(id -u)" != 0 ] && have sudo && sudo docker info >/dev/null 2>&1; then DOCKER=(sudo docker); return 0; fi
  return 1
}
need_docker() {
  if ! docker_ready; then
    if have docker; then
      agree "Docker staat erop, maar draait niet. Nu starten? (sudo systemctl enable --now docker)" \
        "Docker is installed, but not running. Start it now? (sudo systemctl enable --now docker)" \
      "Docker ist installiert, läuft aber nicht. Jetzt starten? (sudo systemctl enable --now docker)" \
      "Docker est installé, mais arrêté. Le démarrer maintenant ? (sudo systemctl enable --now docker)" \
      "Docker está instalado, pero no está en marcha. ¿Iniciarlo ahora? (sudo systemctl enable --now docker)" ||
        die "Zonder Docker gaat het niet verder." "This cannot continue without Docker." \
      "Ohne Docker geht es nicht weiter." \
      "Impossible de continuer sans Docker." \
      "No se puede continuar sin Docker."
      as_root systemctl enable --now docker
    else
      local how="curl -fsSL https://get.docker.com | sudo sh"
      ! have pacman || how="sudo pacman -S docker docker-compose docker-buildx"
      agree "Docker ontbreekt. Smidvi gebruikt het om alles klaar te zetten. Nu installeren? ($how)" \
        "Docker is missing. Smidvi uses it to get everything ready. Install it now? ($how)" \
      "Docker fehlt. Smidvi braucht es für die Einrichtung. Jetzt installieren? ($how)" \
      "Docker est absent. Smidvi en a besoin pour l’installation. L’installer maintenant ? ($how)" \
      "Falta Docker. Smidvi lo necesita para la instalación. ¿Instalarlo ahora? ($how)" ||
        die "Zonder Docker gaat het niet verder." "This cannot continue without Docker." \
      "Ohne Docker geht es nicht weiter." \
      "Impossible de continuer sans Docker." \
      "No se puede continuar sin Docker."
      say "Docker installeren ..." "Installing Docker ..." \
      "Docker wird installiert ..." \
      "Installation de Docker ..." \
      "Instalando Docker ..."
      as_root true
      mkdir -p "$BASE"; chmod 700 "$BASE"
      if have pacman; then
        quietly as_root pacman -S --needed --noconfirm docker docker-compose docker-buildx
      else
        local script; script=$(mktemp)
        curl -fsSL https://get.docker.com -o "$script"
        quietly as_root sh "$script"
        rm -f "$script"
      fi
      as_root systemctl enable --now docker >/dev/null 2>&1
    fi
    docker_ready || die "Docker antwoordt niet. Kijk met: sudo systemctl status docker" "Docker does not answer. Look with: sudo systemctl status docker" \
      "Docker antwortet nicht. Prüfe es mit: sudo systemctl status docker" \
      "Docker ne répond pas. Vérifiez avec : sudo systemctl status docker" \
      "Docker no responde. Compruébalo con: sudo systemctl status docker"
  fi
  "${DOCKER[@]}" compose version >/dev/null 2>&1 ||
    die "Docker Compose ontbreekt. Installeer het pakket docker-compose-plugin (of docker-compose) en start opnieuw." \
      "Docker Compose is missing. Install the package docker-compose-plugin (or docker-compose) and start again." \
      "Docker Compose fehlt. Installiere das Paket docker-compose-plugin (oder docker-compose) und starte erneut." \
      "Docker Compose est absent. Installez le paquet docker-compose-plugin (ou docker-compose) et recommencez." \
      "Falta Docker Compose. Instala el paquete docker-compose-plugin (o docker-compose) y vuelve a empezar."
}

# ---- settings -------------------------------------------------------------

KEYS=(LANGUAGE PLACE RIGHTS REACH DOMAIN BIND PROXY PORT TAG OLD_TAG NET ZONE PROJECT)
save() {
  local k
  mkdir -p "$BASE"; chmod 700 "$BASE"
  for k in "${KEYS[@]}"; do printf '%s=%q\n' "$k" "${!k:-}"; done >"$BASE/settings.new"
  mv "$BASE/settings.new" "$BASE/settings"
}
load() {
  [ -f "$BASE/settings" ] || die "Smidvi is hier nog niet geinstalleerd." "Smidvi is not installed here yet." \
      "Smidvi ist hier noch nicht installiert." \
      "Smidvi n’est pas encore installé ici." \
      "Smidvi aún no está instalado aquí."
  local language=${ASKED_LANGUAGE:-}
  # shellcheck disable=SC1091
  . "$BASE/settings"
  check_project
  LANGUAGE=${language:-$LANGUAGE}
}

public_url() {
  case "$REACH" in domain|proxy) printf 'https://%s' "$DOMAIN" ;; esac
}
address() {
  case "$REACH" in
    domain|proxy) public_url ;;
    home) printf 'http://%s:%s' "$(own_ip)" "$PORT" ;;
    *) printf 'http://127.0.0.1:%s' "$PORT" ;;
  esac
}
inside() { if [ "$BIND" = 0.0.0.0 ]; then printf 'http://127.0.0.1:%s' "$PORT"; else printf 'http://%s:%s' "$BIND" "$PORT"; fi; }

# Runs deploy/install.sh of the current version with the kept choices.
stack() {
  local extra="" lift=() proxy=$PROXY
  if [ -n "$NET" ]; then extra=net; fi
  if [ "$REACH" = domain ]; then extra="net https"; proxy=$NET.2; elif [ "$PROXY" = here ]; then proxy=$NET.1; fi
  [ "${DOCKER[0]}" != sudo ] || lift=(sudo)
  "${lift[@]}" env SMIDVI_TAG="$TAG" SMIDVI_PROJECT="$PROJECT" SMIDVI_PORT="$PORT" SMIDVI_BIND="$BIND" SMIDVI_PROXY="$proxy" \
    SMIDVI_PUBLIC_URL="$(public_url)" SMIDVI_ZONE="$ZONE" SMIDVI_NET="$NET" SMIDVI_DOMAIN="$DOMAIN" SMIDVI_TLS="${SMIDVI_TLS:-}" \
    SMIDVI_EXTRA="$extra" "$BASE/app/deploy/install.sh" shielded "$@"
}
# The web address in front of a Smidvi with full rights.
outside() {
  local lift=()
  [ "${DOCKER[0]}" != sudo ] || lift=(sudo)
  "${lift[@]}" env SMIDVI_PROJECT="$PROJECT" SMIDVI_PORT="$PORT" SMIDVI_DOMAIN="$DOMAIN" SMIDVI_TLS="${SMIDVI_TLS:-}" \
    docker compose -f "$BASE/app/deploy/compose.outside.yml" -p "$PROJECT" "$@"
}
user_units() { XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)} systemctl --user "$@"; }

begin() {
  if [ "$RIGHTS" = shielded ]; then stack up --quiet-pull; else
    user_units start "$UNIT" || return 1
    if [ "$REACH" = domain ]; then outside up -d; fi
  fi
}
halt() {
  if [ "$RIGHTS" = shielded ]; then stack stop; else
    if [ "$REACH" = domain ]; then outside stop || return 1; fi
    user_units stop "$UNIT"
  fi
}
healthy() {
  for _ in $(seq 1 "${1:-60}"); do
    ! curl -fsS --max-time 3 "$(inside)/health" >/dev/null 2>&1 || { front; return 0; }
    sleep 1
  done
  return 1
}

# The https part starts a moment later than Smidvi itself; it may take longer when the certificate is new.
front() {
  [ "$REACH" = domain ] || return 0
  for _ in $(seq 1 10); do
    ! curl -ksS --max-time 2 --resolve "$DOMAIN:443:127.0.0.1" "https://$DOMAIN/health" >/dev/null 2>&1 || return 0
    sleep 1
  done
}

start_code() {
  if [ "$RIGHTS" = shielded ]; then
    "${DOCKER[@]}" exec "$PROJECT-smidvi-1" cat /data/setup-code 2>/dev/null || true
  else
    cat "$BASE/data/setup-code" 2>/dev/null || true
  fi
}

show_link() {
  local code; code=$(start_code)
  if [ -n "$code" ]; then
    head_ "Open deze link om te beginnen:" "Open this link to begin:" \
      "Öffne diesen Link, um zu beginnen:" \
      "Ouvrez ce lien pour commencer :" \
      "Abre este enlace para empezar:"
    printf '\n  %s/#code=%s&rights=%s\n\n' "$(address)" "$code" "$RIGHTS"
    say "Je maakt daar de eigenaar aan, koppelt een AI en maakt je eerste agent.
De link werkt een keer. Deel hem met niemand: wie hem gebruikt, wordt eigenaar." \
      "There you create the owner, connect an AI and make your first agent.
The link works once. Do not share it: whoever uses it becomes the owner." \
      "Dort legst du den Besitzer an, verbindest eine KI und erstellst deinen ersten Agenten. Der Link funktioniert einmal. Gib ihn nicht weiter: Wer ihn benutzt, wird Besitzer." \
      "Vous y créez le propriétaire, connectez une IA et créez votre premier agent. Le lien fonctionne une seule fois. Ne le partagez pas : toute personne qui l’utilise devient propriétaire." \
      "Allí creas el propietario, conectas una IA y creas tu primer agente. El enlace funciona una sola vez. No lo compartas: quien lo use será el propietario."
  else
    head_ "Smidvi staat op:" "Smidvi is at:" \
      "Adresse von Smidvi:" \
      "Adresse de Smidvi :" \
      "Dirección de Smidvi:"
    printf '\n  %s\n\n' "$(address)"
  fi
}

# ---- getting Smidvi --------------------------------------------------------

# Puts a new version in $BASE/app.new, ready to use.
fetch() {
  local new=$BASE/app.new here="" pack sum
  mkdir -p "$BASE"; chmod 700 "$BASE"
  rm -rf "$new"; mkdir -p "$new"
  if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then here=$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd); fi
  if [ -n "$here" ] && [ "$here" != "$BASE/app" ] && [ -f "$here/deploy/compose.shielded.yml" ]; then
    head_ "Smidvi uit $here gebruiken" "Using Smidvi from $here" \
      "Smidvi aus $here wird verwendet" \
      "Utilisation de Smidvi depuis $here" \
      "Usando Smidvi desde $here"
    if [ -f "$here/RELEASE" ]; then tar -C "$here" -cf - . | tar -C "$new" -xf -; return; fi
    tar -C "$here" --exclude=./.git --exclude=./.test --exclude=target --exclude=node_modules --exclude=./web/dist -cf - . | tar -C "$new" -xf -
  else
    head_ "Smidvi ophalen" "Getting Smidvi" \
      "Smidvi wird heruntergeladen" \
      "Téléchargement de Smidvi" \
      "Descargando Smidvi"
    pack=$BASE/download.tar.gz
    if curl -fsSL --retry 2 -o "$pack" "$DOWNLOADS/smidvi-linux-x64.tar.gz" 2>/dev/null; then
      sum=$(curl -fsSL --retry 2 "$DOWNLOADS/SHA256SUMS" | awk '$2 ~ /^\*?smidvi-linux-x64\.tar\.gz$/ {print $1}') || true
      if [ -z "$sum" ] || [ "$sum" != "$(sha256sum "$pack" | cut -d' ' -f1)" ]; then
        rm -f "$pack"
        die "De download klopt niet met zijn controlegetal. Er is niets veranderd." "The download does not match its checksum. Nothing has changed." \
      "Der Download passt nicht zu seiner Prüfsumme. Es wurde nichts geändert." \
      "Le téléchargement ne correspond pas à sa somme de contrôle. Rien n’a changé." \
      "La descarga no coincide con su suma de comprobación. No ha cambiado nada."
      fi
      tar -C "$new" --strip-components=1 -xzf "$pack"
      rm -f "$pack"
      return
    fi
    curl -fsSL --retry 2 -o "$pack" "$SOURCE" ||
      die "Ophalen lukt niet. Is er internet?" "The download failed. Is there an internet connection?" \
      "Der Download ist fehlgeschlagen. Besteht eine Internetverbindung?" \
      "Le téléchargement a échoué. Y a-t-il une connexion Internet ?" \
      "La descarga ha fallado. ¿Hay conexión a Internet?"
    tar -C "$new" --strip-components=1 -xzf "$pack"
    rm -f "$pack"
  fi
  build_source "$new"
}

build_source() {
  local new=$1 box memory jobs
  need_docker
  memory=$(awk '/^(MemAvailable|SwapFree):/ {n += $2} END {print int(n / 1024)}' /proc/meminfo)
  if [ "$memory" -lt 2500 ]; then
    agree "Er is maar $memory MB geheugen vrij en bouwen vraagt ongeveer 2500 MB. Toch proberen?" \
      "Only $memory MB of memory is free and building needs about 2500 MB. Try anyway?" \
      "Es sind nur $memory MB Arbeitsspeicher frei, zum Bauen braucht es etwa 2500 MB. Trotzdem versuchen?" \
      "Seulement $memory Mo de mémoire sont libres, et la construction en demande environ 2500. Essayer quand même ?" \
      "Solo hay $memory MB de memoria libres y la compilación necesita unos 2500 MB. ¿Intentarlo de todos modos?" || die "Gestopt." "Stopped." \
      "Abgebrochen." \
      "Arrêté." \
      "Detenido."
  fi
  say "Er is nog geen kant-en-klare download, dus Smidvi wordt hier gebouwd. Dat duurt vaak 5 tot 20 minuten." \
    "There is no ready-made download yet, so Smidvi is built here. That often takes 5 to 20 minutes." \
      "Es gibt noch keinen fertigen Download, deshalb wird Smidvi hier gebaut. Das dauert oft 5 bis 20 Minuten." \
      "Il n’y a pas encore de téléchargement prêt à l’emploi, Smidvi est donc construit ici. Cela prend souvent 5 à 20 minutes." \
      "Todavía no hay una descarga preparada, así que Smidvi se compila aquí. Suele tardar entre 5 y 20 minutos."
  jobs=$((memory / 1200)); [ "$jobs" -ge 1 ] || jobs=1
  [ "$jobs" -le "$(nproc)" ] || jobs=$(nproc)
  quietly "${DOCKER[@]}" build --build-arg "JOBS=$jobs" -f "$new/deploy/source.Dockerfile" -t "smidvi-source:$NEW_TAG" "$new"
  box=$("${DOCKER[@]}" create "smidvi-source:$NEW_TAG")
  mkdir -p "$new/target/release"
  "${DOCKER[@]}" cp -q "$box:/smidvi" "$new/target/release/smidvi"
  "${DOCKER[@]}" cp -q "$box:/web" "$new/web/dist"
  "${DOCKER[@]}" rm "$box" >/dev/null
  "${DOCKER[@]}" image rm "smidvi-source:$NEW_TAG" >/dev/null 2>&1 || true
  [ "${DOCKER[0]}" != sudo ] || sudo chown -R "$(id -u):$(id -g)" "$new"
}

# Long work goes to a log; only when it fails do you see the end of it.
quietly() {
  local log=$BASE/install.log pid
  "$@" >"$log" 2>&1 & pid=$!
  while kill -0 "$pid" 2>/dev/null; do [ ! -t 1 ] || printf '.'; sleep 3; done
  [ ! -t 1 ] || printf '\n'
  if ! wait "$pid"; then
    tail -25 "$log" >&2
    die "Dit is niet gelukt. Alles staat in $log" "This did not work. The full log is in $log" \
      "Das hat nicht geklappt. Alles steht in $log" \
      "Cela n’a pas fonctionné. Tout est dans $log" \
      "No ha funcionado. Todo está en $log"
  fi
}

images() {
  local lift=()
  head_ "De programma's voor de agents klaarzetten (ongeveer 3,5 GB)" "Getting the programs for the agents ready (about 3.5 GB)" \
      "Programme für die Agenten werden vorbereitet (etwa 3,5 GB)" \
      "Préparation des programmes pour les agents (environ 3,5 Go)" \
      "Preparando los programas para los agentes (unos 3,5 GB)"
  [ "${DOCKER[0]}" != sudo ] || lift=(sudo)
  quietly "${lift[@]}" env SMIDVI_TAG="$NEW_TAG" "$BASE/app.new/deploy/build.sh"
}

swap_in() {
  rm -rf "$BASE/app.old"
  [ ! -d "$BASE/app" ] || mv "$BASE/app" "$BASE/app.old"
  mv "$BASE/app.new" "$BASE/app"
}

is_our_cli_link() {
  local p=$1 raw resolved base_real
  [ -L "$p" ] || return 1
  raw=$(readlink -- "$p" 2>/dev/null || true)
  resolved=$(readlink -m -- "$p" 2>/dev/null || true)
  base_real=$(realpath -m -- "$BASE" 2>/dev/null || printf '%s' "$BASE")
  case "$raw" in
    "$BASE/app/install.sh"|"$BASE/app.old/install.sh") return 0 ;;
  esac
  case "$resolved" in
    "$base_real/app/install.sh"|"$base_real/app.old/install.sh") return 0 ;;
    *) return 1 ;;
  esac
}

remove_cli_links() {
  local p
  for p in "$HOME/.local/bin/smidvi" "$HOME/.local/bin/smidvi-server"; do
    if is_our_cli_link "$p"; then rm -f "$p"; fi
  done
}

command_link() {
  local cli=$HOME/.local/bin/smidvi legacy=$HOME/.local/bin/smidvi-server
  mkdir -p "$HOME/.local/bin"
  chmod +x "$BASE/app/install.sh"
  if [ -e "$cli" ] || [ -L "$cli" ]; then
    if is_our_cli_link "$cli"; then
      ln -sfn "$BASE/app/install.sh" "$cli"
    else
      if is_our_cli_link "$legacy"; then
        ln -sfn "$BASE/app/install.sh" "$legacy"
        say "Let op: $cli bestaat al en is niet van Smidvi; niet overschreven. Blijf '$legacy' of '$BASE/app/install.sh' gebruiken." \
          "Note: $cli already exists and is not managed by Smidvi; left untouched. Keep using '$legacy' or '$BASE/app/install.sh'." \
      "Hinweis: $cli ist schon vorhanden und gehört nicht zu Smidvi; nicht überschrieben. Nutze weiter '$legacy' oder '$BASE/app/install.sh'." \
      "Attention : $cli existe déjà et n’appartient pas à Smidvi ; rien n’a été écrasé. Continuez avec '$legacy' ou '$BASE/app/install.sh'." \
      "Atención: $cli ya existe y no es de Smidvi; no se ha sobrescrito. Sigue usando '$legacy' o '$BASE/app/install.sh'." >&2
      else
        say "Let op: $cli bestaat al en is niet van Smidvi; niet overschreven. Gebruik '$BASE/app/install.sh' voor beheer." \
          "Note: $cli already exists and is not managed by Smidvi; left untouched. Use '$BASE/app/install.sh' to manage Smidvi." \
      "Hinweis: $cli ist schon vorhanden und gehört nicht zu Smidvi; nicht überschrieben. Nutze '$BASE/app/install.sh' zur Verwaltung." \
      "Attention : $cli existe déjà et n’appartient pas à Smidvi ; rien n’a été écrasé. Utilisez '$BASE/app/install.sh' pour gérer Smidvi." \
      "Atención: $cli ya existe y no es de Smidvi; no se ha sobrescrito. Usa '$BASE/app/install.sh' para gestionar Smidvi." >&2
      fi
    fi
  else
    ln -sfn "$BASE/app/install.sh" "$cli"
  fi
  if is_our_cli_link "$cli" && [ "$(readlink -- "$cli" 2>/dev/null || true)" = "$BASE/app/install.sh" ] && is_our_cli_link "$legacy"; then
    rm -f "$legacy"
  fi
}

migrate_cli_link() {
  local cli=$HOME/.local/bin/smidvi legacy=$HOME/.local/bin/smidvi-server
  [ -f "$BASE/app/install.sh" ] || return 0
  if is_our_cli_link "$legacy"; then
    command_link
    if is_our_cli_link "$cli"; then
      say "Terminalcommando bijgewerkt: gebruik voortaan 'smidvi' (bijvoorbeeld 'smidvi status' of 'smidvi update')." \
        "Terminal command updated: use 'smidvi' from now on (for example 'smidvi status' or 'smidvi update')." \
      "Terminalbefehl aktualisiert: Nutze ab jetzt 'smidvi' (zum Beispiel 'smidvi status' oder 'smidvi update')." \
      "Commande de terminal mise à jour : utilisez désormais 'smidvi' (par exemple 'smidvi status' ou 'smidvi update')." \
      "Comando de terminal actualizado: a partir de ahora usa 'smidvi' (por ejemplo 'smidvi status' o 'smidvi update')." >&2
    fi
  fi
}

# ---- full rights: AI programs and the service -----------------------------

AI_PROGRAMS=(claude-agent-acp codex-acp antigravity opencode qwen)
brain_path() { printf '%s' "$BASE/programs/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin"; }

get_program() { # name url sha256 files...
  local name=$1 url=$2 sum=$3 file; shift 3
  local dir=$BASE/programs/$name pack=$BASE/programs/$name.tar.gz
  mkdir -p "$dir" "$BASE/programs/bin"
  curl -fsSL --retry 3 -o "$pack" "$url"
  if ! echo "$sum  $pack" | sha256sum -c - >/dev/null 2>&1; then rm -f "$pack"; return 1; fi
  tar -xzf "$pack" -C "$dir"; rm -f "$pack"
  for file in "$@"; do ln -sfn "$dir/$file" "$BASE/programs/bin/$file"; done
}

# The same versions and checksums as deploy/Dockerfile; test/all.mjs compares them.
programs() {
  local p missing=() path; path=$(brain_path)
  for p in "${AI_PROGRAMS[@]}"; do PATH="$path:$PATH" have "$p" || missing+=("$p"); done
  [ ${#missing[@]} -gt 0 ] || return 0
  if [ -z "$PROGRAMS" ]; then
    if agree "Deze AI-programma's ontbreken nog: ${missing[*]}. Nu installeren in $BASE/programs?" \
      "These AI programs are missing: ${missing[*]}. Install them in $BASE/programs now?" \
      "Diese KI-Programme fehlen noch: ${missing[*]}. Jetzt in $BASE/programs installieren?" \
      "Ces programmes d’IA sont absents : ${missing[*]}. Les installer maintenant dans $BASE/programs ?" \
      "Faltan estos programas de IA: ${missing[*]}. ¿Instalarlos ahora en $BASE/programs?"; then PROGRAMS=yes; else PROGRAMS=no; fi
  fi
  [ "$PROGRAMS" = yes ] || return 0
  for p in "${missing[@]}"; do
    say "  $p ..." "  $p ..." \
      "  $p ..." \
      "  $p ..." \
      "  $p ..."
    case "$p" in
      claude-agent-acp)
        get_program claude https://github.com/agentclientprotocol/claude-agent-acp/releases/download/v0.120.1/claude-agent-acp-linux-x64.tar.gz \
          2822464cf5d98510b2e46c8dee2586e0947236dc78f5e28d3cd47ea698a2327f claude-agent-acp claude ;;
      antigravity)
        get_program antigravity https://storage.googleapis.com/antigravity-public/antigravity-cli/1.6.2-5702762789470208/linux-x64/cli_linux_x64.tar.gz \
          5d27b2b25f8a142815bf412d9a0bbde5e0cba4839f04616e6032f142b190736a antigravity ;;
      opencode)
        get_program opencode https://github.com/anomalyco/opencode/releases/download/v2.6.7/opencode-linux-x64.tar.gz \
          528ca8f31e1260ac12e3a1898227637fec5254fd0286f0b56dbe740b8ba87217 opencode ;;
      codex-acp) npm_program @agentclientprotocol/codex-acp@2.18.0 codex-acp codex ;;
      qwen) npm_program @qwen-code/qwen-code@0.33.1 qwen ;;
    esac || say "  $p is niet gelukt. Smidvi werkt ook zonder; probeer het later met: smidvi update" \
      "  $p did not work. Smidvi works without it; try again later with: smidvi update" \
      "  $p hat nicht geklappt. Smidvi läuft auch ohne; versuche es später mit: smidvi update" \
      "  $p n’a pas fonctionné. Smidvi marche aussi sans ; réessayez plus tard avec : smidvi update" \
      "  $p no ha funcionado. Smidvi funciona sin él; inténtalo más tarde con: smidvi update"
  done
}

# Two of the AI programs need Node.js 22 or newer. If it is not there, Smidvi gets its own copy, only for itself.
own_node() {
  local path found name=node-v24.24.0-linux-x64 c; path=$(brain_path):$PATH
  found=$(PATH="$path" node --version 2>/dev/null || true); found=${found#v}; found=${found%%.*}
  if [[ $found =~ ^[0-9]+$ ]] && [ "$found" -ge 22 ] && PATH="$path" have npm; then return 0; fi
  get_program node "https://nodejs.org/dist/v24.24.0/$name.tar.gz" dde10a3a9dc4b3a942ecd0aef322dd9ed3ad869eebe7988cfba8101efd6ea937 || return 1
  for c in node npm npx; do ln -sfn "$BASE/programs/node/$name/bin/$c" "$BASE/programs/bin/$c"; done
}

npm_program() { # package commands...
  local package=$1 c found; shift
  own_node || return 1
  mkdir -p "$BASE/programs/bin"
  PATH="$(brain_path):$PATH" npm install --prefix "$BASE/programs/npm" --no-audit --no-fund --silent "$package" || return 1
  for c in "$@"; do
    found=$BASE/programs/npm/node_modules/.bin/$c
    [ ! -e "$found" ] || ln -sfn "$found" "$BASE/programs/bin/$c"
  done
}

toml() { # key value: replaces one line of smidvi.toml
  local value=${2//\\/\\\\}; value=${value//&/\\&}; value=${value//|/\\|}
  sed -i "s|^$1 = .*|$1 = $value|" "$BASE/smidvi.toml"
}
service() {
  local proxy=$PROXY
  case "$proxy" in here|'') proxy=127.0.0.1 ;; esac
  if [ ! -f "$BASE/smidvi.toml" ]; then
    cp "$BASE/app/deploy/smidvi-full.toml" "$BASE/smidvi.toml"
    chmod 600 "$BASE/smidvi.toml"
    toml container false
  fi
  toml listen "\"$BIND:$PORT\""
  toml data "\"$BASE/data\""
  toml web "\"$BASE/app/web/dist\""
  toml zone "\"$ZONE\""
  toml trusted_proxy "\"$proxy\""
  toml public_url "\"$(public_url)\""
  mkdir -p "$BASE/data" "$UNITS"; chmod 700 "$BASE/data"
  "$BASE/app/target/release/smidvi" check "$BASE/smidvi.toml" >/dev/null || return 1
  cat >"$UNITS/$UNIT" <<UNIT_END
[Unit]
Description=Smidvi, your own AI agents
After=network-online.target

[Service]
ExecStart="$BASE/app/target/release/smidvi" serve "$BASE/smidvi.toml"
Environment="PATH=$(brain_path)"
WorkingDirectory=%h
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
UNIT_END
  user_units daemon-reload || die "systemd werkt hier niet voor je gebruiker. Log gewoon in als die gebruiker (geen su) en probeer opnieuw." \
    "systemd does not work for your user here. Sign in as that user directly (not with su) and try again." \
      "systemd funktioniert hier nicht für deinen Benutzer. Melde dich direkt als dieser Benutzer an (nicht mit su) und versuche es noch einmal." \
      "systemd ne fonctionne pas ici pour votre utilisateur. Connectez-vous directement avec cet utilisateur (pas avec su) et réessayez." \
      "systemd no funciona aquí para tu usuario. Inicia sesión directamente con ese usuario (no con su) e inténtalo de nuevo."
  user_units enable "$UNIT" >/dev/null 2>&1
  if [ "$PLACE" = server ]; then
    # Without this the service stops when you sign out of the server.
    loginctl enable-linger "$(id -un)" 2>/dev/null || as_root loginctl enable-linger "$(id -un)"
  fi
}

# ---- your data ------------------------------------------------------------

LAST_BACKUP=""
backup() {
  local file
  mkdir -p "$BASE/backups" || return 1
  chmod 700 "$BASE/backups" || return 1
  file=$(mktemp "$BASE/backups/$(date +%Y%m%d-%H%M%S%N).XXXXXX.part") || return 1
  if ! (umask 077
    if [ "$RIGHTS" = shielded ]; then
      "${DOCKER[@]}" run --rm -u 0 --entrypoint tar -v "$PROJECT-data:/data:ro" "smidvi:$TAG" -C /data --exclude=./run -czf - . >"$file"
    else
      tar -C "$BASE/data" --exclude=./run -czf - . >"$file"
    fi) || ! valid_backup "$file"; then
    rm -f -- "$file"
    say "De back-up is mislukt." "Backup failed." \
      "Die Sicherung ist fehlgeschlagen." \
      "La sauvegarde a échoué." \
      "La copia de seguridad ha fallado." >&2
    return 1
  fi
  LAST_BACKUP=${file%.part}.tar.gz
  mv -- "$file" "$LAST_BACKUP" || return 1
  say "Kopie van je gegevens: $LAST_BACKUP" "Copy of your data: $LAST_BACKUP" \
      "Kopie deiner Daten: $LAST_BACKUP" \
      "Copie de vos données : $LAST_BACKUP" \
      "Copia de tus datos: $LAST_BACKUP"
}
valid_backup() {
  gzip -t "$1" && tar -tzf "$1" ./smidvi.db >/dev/null
}
# Pause writes to SQLite and files together. Leave a stopped installation stopped.
manual_backup() (
  local active
  if [ "$RIGHTS" = shielded ]; then
    active=$("${DOCKER[@]}" inspect -f '{{.State.Running}}' "$PROJECT-smidvi-1")
  elif user_units is-active --quiet "$UNIT"; then active=true
  elif [ "$?" = 3 ]; then active=false
  else die "Kan de status niet bepalen." "Cannot determine service state." \
      "Der Status lässt sich nicht feststellen." \
      "Impossible de déterminer l’état du service." \
      "No se puede determinar el estado del servicio."; fi
  if [ "$active" = true ]; then
    halt
    trap 'begin >/dev/null && healthy || exit 1' EXIT
  fi
  backup
)
put_back() { # file
  valid_backup "$1" || die "Ongeldige back-up." "Invalid backup." \
      "Ungültige Sicherung." \
      "Sauvegarde non valide." \
      "Copia de seguridad no válida."
  if [ "$RIGHTS" = shielded ]; then
    "${DOCKER[@]}" run --rm -i -u 0 --entrypoint sh -v "$PROJECT-data:/data" "smidvi:$TAG" \
      -c 'find /data -mindepth 1 -maxdepth 1 ! -name run -exec rm -rf {} + && tar -C /data -xzpf -' <"$1"
  else
    find "$BASE/data" -mindepth 1 -maxdepth 1 ! -name run -exec rm -rf {} +
    tar -C "$BASE/data" -xzpf "$1"
  fi
}

# ---- commands -------------------------------------------------------------

free_net() {
  local used
  used=$({ ip -4 route 2>/dev/null || true
    "${DOCKER[@]}" network ls -q | xargs -r "${DOCKER[@]}" network inspect -f '{{range .IPAM.Config}}{{.Subnet}} {{end}}'
  }) || die "Kan de Docker-netwerken niet controleren." "Could not check Docker networks." \
      "Die Docker-Netzwerke konnten nicht geprüft werden." \
      "Impossible de vérifier les réseaux Docker." \
      "No se pudieron comprobar las redes de Docker."
  # Compare network numbers at the shorter prefix, including host routes.
  if awk '
    { for(i=1;i<=NF;i++) {
        if ($i !~ /^[0-9]+[.][0-9]+[.][0-9]+[.][0-9]+(\/[0-9]+)?$/) continue
        parts=split($i,a,/[.\/]/)
        bits=parts==5 ? a[5]+0 : 32
        if(bits<1 || bits>32) continue
        block=2^(32-(bits<24 ? bits : 24))
        addr=((a[1]*256+a[2])*256+a[3])*256+a[4]
        for(n=80;n<=119;n++)
          if(int(addr/block)==int(((10*256+213)*256+n)*256/block)) busy[n]=1
    }}
    END {for(n=80;n<=119;n++) if(!busy[n]) {print "10.213." n; exit 0}; exit 1}
  ' <<<"$used"; then return 0; fi
  die "Er is geen vrij intern netwerk te vinden." "No free internal network was found." \
      "Es wurde kein freies internes Netzwerk gefunden." \
      "Aucun réseau interne libre n’a été trouvé." \
      "No se encontró ninguna red interna libre."
}

check_room() {
  local room; room=$(df -Pm "$HOME" | awk 'NR == 2 {print $4}')
  [ "$room" -ge 12000 ] || agree "Er is maar $room MB vrij op de schijf en Smidvi vraagt ongeveer 12000 MB. Toch doorgaan?" \
    "Only $room MB is free on the disk and Smidvi needs about 12000 MB. Continue anyway?" \
      "Auf der Festplatte sind nur $room MB frei, Smidvi braucht etwa 12000 MB. Trotzdem weitermachen?" \
      "Seulement $room Mo sont libres sur le disque, et Smidvi a besoin d’environ 12000 Mo. Continuer quand même ?" \
      "Solo hay $room MB libres en el disco y Smidvi necesita unos 12000 MB. ¿Continuar de todos modos?" || die "Gestopt." "Stopped." \
      "Abgebrochen." \
      "Arrêté." \
      "Detenido."
}

install() {
  [ "$(uname -s)" = Linux ] || die "Dit script is voor Linux. Voor Windows is er SmidviSetup, zie de README." "This script is for Linux. For Windows there is SmidviSetup, see the README." \
      "Dieses Skript ist für Linux. Für Windows gibt es SmidviSetup, siehe README." \
      "Ce script est pour Linux. Pour Windows, il y a SmidviSetup, voir le README." \
      "Este script es para Linux. Para Windows está SmidviSetup, consulta el README."
  [ "$(uname -m)" = x86_64 ] || die "Smidvi werkt nu alleen op computers met een 64-bits Intel- of AMD-processor (x86_64)." "Smidvi only works on computers with a 64-bit Intel or AMD processor (x86_64) for now." \
      "Smidvi läuft derzeit nur auf Computern mit einem 64-Bit-Prozessor von Intel oder AMD (x86_64)." \
      "Smidvi ne fonctionne pour l’instant que sur les ordinateurs avec un processeur Intel ou AMD 64 bits (x86_64)." \
      "Por ahora Smidvi solo funciona en ordenadores con procesador Intel o AMD de 64 bits (x86_64)."
  local p; for p in curl tar gzip sha256sum awk sed; do have "$p" || die "Het programma $p ontbreekt. Installeer het en start opnieuw." "The program $p is missing. Install it and start again." \
      "Das Programm $p fehlt. Installiere es und starte erneut." \
      "Le programme $p est absent. Installez-le et recommencez." \
      "Falta el programa $p. Instálalo y vuelve a empezar."; done
  [ ! -f "$BASE/settings" ] || die "Smidvi staat er al. Gebruik: smidvi update, status of uninstall." "Smidvi is already installed. Use: smidvi update, status or uninstall." \
      "Smidvi ist schon installiert. Nutze: smidvi update, status oder uninstall." \
      "Smidvi est déjà installé. Utilisez : smidvi update, status ou uninstall." \
      "Smidvi ya está instalado. Usa: smidvi update, status o uninstall."

  if [ -z "${ASKED_LANGUAGE:-${SMIDVI_LANG:-}}" ]; then
    local chosen=""
    pick chosen "Language / Taal / Sprache / Langue / Idioma" "en|English" "nl|Nederlands" "de|Deutsch" "fr|Français" "es|Español"
    LANGUAGE=$chosen
  fi
  if [ "$FRESH" = 1 ] && { [ -e "$BASE/data" ] || [ -e "$BASE/settings.old" ]; }; then
    die "Hier staan nog gegevens. Hervat zonder --fresh of gebruik bash install.sh uninstall --erase-data om apart te wissen. Er is niets gewist." "Data already exists here. Resume without --fresh or run bash install.sh uninstall --erase-data separately. Nothing was erased." \
      "Hier liegen noch Daten. Mach ohne --fresh weiter oder lösche sie separat mit bash install.sh uninstall --erase-data. Es wurde nichts gelöscht." \
      "Des données existent déjà ici. Reprenez sans --fresh ou supprimez-les séparément avec bash install.sh uninstall --erase-data. Rien n’a été effacé." \
      "Aquí ya hay datos. Continúa sin --fresh o bórralos aparte con bash install.sh uninstall --erase-data. No se ha borrado nada."
  fi
  head_ "Smidvi installeren" "Installing Smidvi" \
      "Smidvi wird installiert" \
      "Installation de Smidvi" \
      "Instalando Smidvi"
  [ "$YES" = 1 ] || say "Een paar vragen, daarna gaat het vanzelf. Enter kiest steeds nummer 1." "A few questions, then it runs by itself. Enter picks number 1 each time." \
      "Ein paar Fragen, danach läuft alles von selbst. Enter wählt jeweils Nummer 1." \
      "Quelques questions, puis tout se fait tout seul. Entrée choisit chaque fois le numéro 1." \
      "Unas pocas preguntas y después todo va solo. Intro elige siempre el número 1."

  say "Je installeert als $(id -un). Na de installatie maak je in de browser je eigen Smidvi-account. Houd de startlink privé." \
    "You are installing as $(id -un). After installation, create your Smidvi account in the browser. Keep the setup link private." \
      "Du installierst als $(id -un). Danach erstellst du im Browser dein Smidvi-Konto. Halte den Einrichtungslink geheim." \
      "Vous installez en tant que $(id -un). Vous créerez ensuite votre compte Smidvi dans le navigateur. Gardez le lien de configuration secret." \
      "Estás instalando como $(id -un). Después crearás tu cuenta de Smidvi en el navegador. Mantén en privado el enlace de configuración."
  pick PLACE "$(t "Waar gebruik je Smidvi?" "Where will you use Smidvi?" \
      "Wo möchtest du Smidvi verwenden?" \
      "Où utiliserez-vous Smidvi ?" \
      "¿Dónde usarás Smidvi?")" \
    "pc|$(t "Alleen op deze computer" "Only on this computer" \
      "Nur auf diesem Computer" \
      "Seulement sur cet ordinateur" \
      "Solo en este ordenador")" \
    "server|$(t "Ook vanaf mijn telefoon en andere computers (deze computer is de server)" "From my phone and other computers too (this computer is the server)" \
      "Auch von meinem Handy und anderen Computern (dieser Computer ist der Server)" \
      "Aussi depuis mon téléphone et d’autres ordinateurs (cet ordinateur est le serveur)" \
      "También desde mi móvil y otros ordenadores (este ordenador es el servidor)")"
  one_of "$PLACE" pc server || die "--place is pc of server." "--place is pc or server." \
      "--place: pc, server." \
      "--place : pc, server." \
      "--place: pc, server."
  pick RIGHTS "$(t "Welke bestanden mogen je AI-assistenten gebruiken? Kies bij twijfel 1." "Which files can your AI assistants use? If unsure, choose 1." \
      "Welche Dateien dürfen deine KI-Assistenten verwenden? Wähle im Zweifel 1." \
      "Quels fichiers vos assistants IA peuvent-ils utiliser ? En cas de doute, choisissez 1." \
      "¿Qué archivos pueden usar tus asistentes de IA? Si tienes dudas, elige 1.")" \
    "shielded|$(t "Afgeschermd: elke agent werkt apart in Docker met de bestanden die je deelt" "Shielded: each agent works separately in Docker with files you share" \
      "Abgeschirmt: Jeder Agent arbeitet getrennt in Docker, mit den Dateien, die du teilst" \
      "Isolé : chaque agent travaille séparément dans Docker, avec les fichiers que vous partagez" \
      "Aislado: cada agente trabaja por separado en Docker, con los archivos que compartes")" \
    "full|$(t "Volledige rechten: agents werken als jouw gebruiker en kunnen bij al je bestanden en programma's" "Full rights: agents work as your user and can reach all your files and programs" \
      "Volle Rechte: Agenten arbeiten als dein Benutzer und kommen an alle deine Dateien und Programme" \
      "Droits complets : les agents travaillent sous votre compte et ont accès à tous vos fichiers et programmes" \
      "Permisos completos: los agentes trabajan con tu usuario y pueden acceder a todos tus archivos y programas")"
  one_of "$RIGHTS" shielded full || die "--rights is shielded of full." "--rights is shielded or full." \
      "--rights: shielded, full." \
      "--rights : shielded, full." \
      "--rights: shielded, full."
  if [ "$RIGHTS" = full ] && [ "$(id -u)" = 0 ]; then
    die "Volledige rechten als root is te gevaarlijk: een agent zou de hele server kunnen wissen. Maak een gewone gebruiker, log daarmee in en start opnieuw. Of kies afgeschermd." \
      "Full rights as root is too dangerous: an agent could erase the whole server. Create a normal user, sign in as that user and start again. Or choose shielded." \
      "Volle Rechte als root sind zu gefährlich: Ein Agent könnte den ganzen Server löschen. Erstelle einen normalen Benutzer, melde dich damit an und starte erneut. Oder wähle abgeschirmt." \
      "Les droits complets en tant que root sont trop dangereux : un agent pourrait effacer tout le serveur. Créez un utilisateur normal, connectez-vous avec et recommencez. Ou choisissez isolé." \
      "Los permisos completos como root son demasiado peligrosos: un agente podría borrar todo el servidor. Crea un usuario normal, inicia sesión con él y vuelve a empezar. O elige aislado."
  fi
  BIND_ASKED=$BIND BIND=127.0.0.1
  if [ "$PLACE" = server ]; then
    pick REACH "$(t "Hoe bereiken je andere apparaten deze server?" "How will your other devices reach this server?" \
      "Wie erreichen deine anderen Geräte diesen Server?" \
      "Comment vos autres appareils accèdent-ils à ce serveur ?" \
      "¿Cómo accederán tus otros dispositivos a este servidor?")" \
      "domain|$(t "Via een eigen webadres, met automatisch https (het adres moet al naar deze server wijzen)" "Through my own web address, with automatic https (the address must already point to this server)" \
      "Über eine eigene Webadresse mit automatischem https (die Adresse muss schon auf diesen Server zeigen)" \
      "Par ma propre adresse web, avec https automatique (l’adresse doit déjà pointer vers ce serveur)" \
      "Con mi propia dirección web y https automático (la dirección ya debe apuntar a este servidor)")" \
      "home|$(t "Alleen in mijn thuisnetwerk of VPN, zonder https" "Only in my home network or VPN, without https" \
      "Nur in meinem Heimnetz oder VPN, ohne https" \
      "Seulement sur mon réseau domestique ou VPN, sans https" \
      "Solo en mi red doméstica o VPN, sin https")" \
      "proxy|$(t "Via mijn eigen reverse proxy (Caddy, nginx, Traefik)" "Through my own reverse proxy (Caddy, nginx, Traefik)" \
      "Über meinen eigenen Reverse Proxy (Caddy, nginx, Traefik)" \
      "Par mon propre proxy inverse (Caddy, nginx, Traefik)" \
      "Con mi propio proxy inverso (Caddy, nginx, Traefik)")"
    one_of "$REACH" domain home proxy || die "--reach is domain, home of proxy." "--reach is domain, home or proxy." \
      "--reach: domain, home, proxy." \
      "--reach : domain, home, proxy." \
      "--reach: domain, home, proxy."
    case "$REACH" in
      domain|proxy)
        DOMAIN=${DOMAIN#https://}; DOMAIN=${DOMAIN%/}
        fill DOMAIN "$(t "Welk webadres? Bijvoorbeeld smidvi.example.com:" "Which web address? For example smidvi.example.com:" \
      "Welche Webadresse? Zum Beispiel smidvi.example.com:" \
      "Quelle adresse web ? Par exemple smidvi.example.com :" \
      "¿Qué dirección web? Por ejemplo smidvi.example.com:")" "" is_domain ;;
      home) BIND=0.0.0.0 ;;
    esac
    if [ "$REACH" = proxy ]; then
      fill PROXY "$(t "Op welk IP-adres staat de proxy? Typ here als hij op deze computer draait:" "At which IP address is the proxy? Type here if it runs on this computer:" \
      "Unter welcher IP-Adresse läuft der Proxy? Gib here ein, wenn er auf diesem Computer läuft:" \
      "À quelle adresse IP se trouve le proxy ? Tapez here s’il tourne sur cet ordinateur :" \
      "¿En qué dirección IP está el proxy? Escribe here si funciona en este ordenador:")" here is_proxy
      if [ "$PROXY" != here ]; then
        BIND=$BIND_ASKED
        fill BIND "$(t "Op welk adres van deze computer moet Smidvi luisteren?" "On which address of this computer should Smidvi listen?" \
      "Unter welcher Adresse dieses Computers soll Smidvi erreichbar sein?" \
      "Sur quelle adresse de cet ordinateur Smidvi doit-il écouter ?" \
      "¿En qué dirección de este ordenador debe escuchar Smidvi?")" "$(own_ip)" is_ip
      fi
    else PROXY=""; fi
    if [ "$REACH" = domain ]; then
      local n; for n in 80 443; do
        ! port_used "$n" || die "Poort $n is al in gebruik, dus hier draait al een webserver. Kies \"eigen reverse proxy\" en laat die naar Smidvi wijzen." \
          "Port $n is in use, so a web server already runs here. Choose \"my own reverse proxy\" and point it to Smidvi." \
      "Port $n ist belegt, hier läuft also schon ein Webserver. Wähle \"meinen eigenen Reverse Proxy\" und lass ihn auf Smidvi zeigen." \
      "Le port $n est utilisé, un serveur web tourne donc déjà ici. Choisissez \"mon propre proxy inverse\" et faites-le pointer vers Smidvi." \
      "El puerto $n está en uso, así que aquí ya funciona un servidor web. Elige \"mi propio proxy inverso\" y haz que apunte a Smidvi."
      done
      have getent && ! getent hosts "$DOMAIN" >/dev/null && say "Let op: $DOMAIN wijst nog nergens heen. Stel dat eerst in bij je domeinnaam, anders komt er geen https." \
        "Note: $DOMAIN does not point anywhere yet. Set that up at your domain provider first, otherwise there will be no https." \
      "Hinweis: $DOMAIN zeigt noch nirgendwohin. Richte das zuerst bei deinem Domainanbieter ein, sonst gibt es kein https." \
      "Attention : $DOMAIN ne pointe encore nulle part. Configurez-le d’abord chez votre fournisseur de domaine, sinon il n’y aura pas de https." \
      "Atención: $DOMAIN aún no apunta a ningún sitio. Configúralo primero en tu proveedor de dominio; si no, no habrá https."
    fi
  else REACH="" DOMAIN="" PROXY=""; fi

  if [ -n "$PORT" ]; then
    [[ $PORT =~ ^[0-9]+$ ]] && [ "$PORT" -ge 1024 ] && [ "$PORT" -le 65535 ] || die "--port is een getal van 1024 tot 65535." "--port is a number from 1024 to 65535." \
      "--port ist eine Zahl von 1024 bis 65535." \
      "--port est un nombre de 1024 à 65535." \
      "--port es un número del 1024 al 65535."
    ! port_used "$PORT" || die "Poort $PORT is al in gebruik." "Port $PORT is in use." \
      "Port $PORT ist schon belegt." \
      "Le port $PORT est déjà utilisé." \
      "El puerto $PORT ya está en uso."
  else
    local default_port=8790
    while port_used "$default_port"; do default_port=$((default_port + 1)); done
    if [ "$REACH" = proxy ] && [ "$YES" = 0 ]; then
      fill PORT "$(t "Op welke poort moet Smidvi luisteren? (1024 tot 65535):" "On which port should Smidvi listen? (1024 to 65535):" \
      "Auf welchem Port soll Smidvi laufen? (1024 bis 65535):" \
      "Sur quel port Smidvi doit-il écouter ? (1024 à 65535) :" \
      "¿En qué puerto debe escuchar Smidvi? (1024 a 65535):")" "$default_port" is_free_port
    else
      PORT=$default_port
    fi
  fi

  ZONE=$(own_zone)
  PROJECT=${SMIDVI_PROJECT:-smidvi}
  check_project
  if [ "$YES" = 0 ]; then
    head_ "Controleer je keuzes" "Check your choices" \
      "Prüfe deine Auswahl" \
      "Vérifiez vos choix" \
      "Comprueba tus opciones"
    say "Gebruiker $(id -un), map $BASE, poort $PORT." "User $(id -un), folder $BASE, port $PORT." \
      "Benutzer $(id -un), Ordner $BASE, Port $PORT." \
      "Utilisateur $(id -un), dossier $BASE, port $PORT." \
      "Usuario $(id -un), carpeta $BASE, puerto $PORT."
    case "$REACH" in
      home) say "Iedereen op je netwerk kan het inlogscherm bereiken. De verbinding is niet versleuteld." "Anyone on your network can reach sign-in. Traffic is not encrypted." \
      "Alle in deinem Netzwerk können die Anmeldeseite erreichen. Die Verbindung ist nicht verschlüsselt." \
      "Toute personne sur votre réseau peut accéder à l’écran de connexion. La connexion n’est pas chiffrée." \
      "Cualquiera en tu red puede acceder a la pantalla de inicio de sesión. La conexión no está cifrada." ;;
      domain) say "Webadres https://$DOMAIN" "Web address https://$DOMAIN" \
      "Webadresse https://$DOMAIN" \
      "Adresse web https://$DOMAIN" \
      "Dirección web https://$DOMAIN" ;;
      proxy) say "Webadres https://$DOMAIN via proxy $PROXY (luistert op $(inside))." "Web address https://$DOMAIN via proxy $PROXY (listening on $(inside))." \
      "Webadresse https://$DOMAIN über Proxy $PROXY (lauscht auf $(inside))." \
      "Adresse web https://$DOMAIN via le proxy $PROXY (écoute sur $(inside))." \
      "Dirección web https://$DOMAIN mediante el proxy $PROXY (escucha en $(inside))." ;;
      *) say "Alleen op deze computer." "Only on this computer." \
      "Nur auf diesem Computer." \
      "Seulement sur cet ordinateur." \
      "Solo en este ordenador." ;;
    esac
    if [ "$RIGHTS" = full ]; then
      say "Een agent kan bestanden van $(id -un) wijzigen of wissen." "An agent can change or delete files belonging to $(id -un)." \
      "Ein Agent kann Dateien von $(id -un) ändern oder löschen." \
      "Un agent peut modifier ou supprimer les fichiers de $(id -un)." \
      "Un agente puede cambiar o eliminar archivos de $(id -un)."
    else
      say "Afgeschermd met Docker." "Shielded with Docker." \
      "Abgeschirmt mit Docker." \
      "Isolé avec Docker." \
      "Aislado con Docker."
    fi
    if [ -e "$BASE/settings.old" ] || [ -e "$BASE/data" ]; then
      say "Je hervat een eerdere installatie met bestaande gegevens." "This resumes a previous installation with existing data." \
      "Du setzt eine frühere Installation mit vorhandenen Daten fort." \
      "Vous reprenez une installation précédente avec des données existantes." \
      "Continúas una instalación anterior con datos existentes."
    fi
    local proceed=""
    pick proceed "$(t "Klopt dit?" "Does this look right?" \
      "Stimmt das?" \
      "Est-ce correct ?" \
      "¿Es correcto?")" "stop|$(t "Stop en start opnieuw om iets te wijzigen" "Stop and rerun to change a choice" \
      "Abbrechen und neu starten, um etwas zu ändern" \
      "Arrêter et recommencer pour modifier un choix" \
      "Parar y volver a empezar para cambiar algo")" "go|$(t "Installeer Smidvi" "Install Smidvi" \
      "Smidvi installieren" \
      "Installer Smidvi" \
      "Instalar Smidvi")"
    [ "$proceed" = go ] || { say "Gestopt voor de installatie." "Stopped before installation." \
      "Vor der Installation abgebrochen." \
      "Arrêté avant l’installation." \
      "Detenido antes de la instalación."; return 0; }
  fi
  NEW_TAG=0.11.1-$(date +%Y%m%d%H%M%S%N)
  if [ "$RIGHTS" = shielded ] || [ "$REACH" = domain ]; then need_docker; fi
  if [ "$RIGHTS" = shielded ] || [ "$REACH" = domain ]; then
    local existing volumes
    existing=$("${DOCKER[@]}" ps -aq --filter "label=com.docker.compose.project=$PROJECT") || die "Docker-controle mislukt." "Docker check failed." \
      "Die Docker-Prüfung ist fehlgeschlagen." \
      "La vérification de Docker a échoué." \
      "La comprobación de Docker ha fallado."
    volumes=$("${DOCKER[@]}" volume ls -q --filter "name=^$PROJECT-(data|tools|boxes|https|box-.*)$") || die "Opslagcontrole mislukt." "Storage check failed." \
      "Die Speicherprüfung ist fehlgeschlagen." \
      "La vérification du stockage a échoué." \
      "La comprobación del almacenamiento ha fallado."
    if [ -n "$volumes" ] && { [ "$FRESH" = 1 ] || ! grep -Fqx "PROJECT=$PROJECT" "$BASE/settings.old" 2>/dev/null; }; then
      die "Docker bevat nog gegevens van $PROJECT. Kies een andere projectnaam of controleer eerst je back-up. Er is niets gewist." "Docker still holds data for $PROJECT. Choose another project name or check your backup first. Nothing was erased." \
      "Docker enthält noch Daten von $PROJECT. Wähle einen anderen Projektnamen oder prüfe zuerst deine Sicherung. Es wurde nichts gelöscht." \
      "Docker contient encore des données de $PROJECT. Choisissez un autre nom de projet ou vérifiez d’abord votre sauvegarde. Rien n’a été effacé." \
      "Docker aún contiene datos de $PROJECT. Elige otro nombre de proyecto o comprueba primero tu copia de seguridad. No se ha borrado nada."
    fi
    if [ -n "$existing" ]; then
      die "Er draait al iets met de naam $PROJECT in Docker. Kies een andere naam: SMIDVI_PROJECT=smidvi2 $0" "Something named $PROJECT already runs in Docker. Choose another name: SMIDVI_PROJECT=smidvi2 $0" \
      "In Docker läuft schon etwas mit dem Namen $PROJECT. Wähle einen anderen Namen: SMIDVI_PROJECT=smidvi2 $0" \
      "Quelque chose nommé $PROJECT tourne déjà dans Docker. Choisissez un autre nom : SMIDVI_PROJECT=smidvi2 $0" \
      "Ya hay algo llamado $PROJECT funcionando en Docker. Elige otro nombre: SMIDVI_PROJECT=smidvi2 $0"
    fi
    if [ "$RIGHTS" = shielded ] && { [ "$REACH" = domain ] || [ "$PROXY" = here ]; }; then NET=$(free_net); fi
  fi
  check_room

  fetch
  local target; target=$(package_version "$BASE/app.new") || target=""
  if [ -n "$target" ]; then NEW_TAG=$target-${NEW_TAG##*-}; fi
  if [ "$RIGHTS" = shielded ]; then images; fi
  swap_in
  TAG=$NEW_TAG
  if [ "$RIGHTS" = full ]; then
    head_ "AI-programma's" "AI programs" \
      "KI-Programme" \
      "Programmes d’IA" \
      "Programas de IA"
    programs
    service
  fi
  save
  command_link
  head_ "Smidvi starten" "Starting Smidvi" \
      "Smidvi wird gestartet" \
      "Démarrage de Smidvi" \
      "Iniciando Smidvi"
  begin >"$BASE/install.log" 2>&1 || { tail -20 "$BASE/install.log" >&2; die "Starten lukt niet." "Starting failed." \
      "Der Start ist fehlgeschlagen." \
      "Le démarrage a échoué." \
      "No se pudo iniciar."; }
  healthy || die "Smidvi antwoordt niet. Kijk met: smidvi status" "Smidvi does not answer. Look with: smidvi status" \
      "Smidvi antwortet nicht. Prüfe es mit: smidvi status" \
      "Smidvi ne répond pas. Vérifiez avec : smidvi status" \
      "Smidvi no responde. Compruébalo con: smidvi status"
  if [ "$REACH" = domain ]; then
    local ok=0
    for _ in $(seq 1 30); do ! curl -fsS --max-time 4 "https://$DOMAIN/health" >/dev/null 2>&1 || { ok=1; break; }; sleep 2; done
    [ "$ok" = 1 ] || say "Let op: https://$DOMAIN antwoordt nog niet. Kijk of het adres naar deze server wijst en of poort 80 en 443 open staan. Smidvi blijft het zelf proberen." \
      "Note: https://$DOMAIN does not answer yet. Check that the address points to this server and that ports 80 and 443 are open. Smidvi keeps trying by itself." \
      "Hinweis: https://$DOMAIN antwortet noch nicht. Prüfe, ob die Adresse auf diesen Server zeigt und die Ports 80 und 443 offen sind. Smidvi versucht es selbst weiter." \
      "Attention : https://$DOMAIN ne répond pas encore. Vérifiez que l’adresse pointe vers ce serveur et que les ports 80 et 443 sont ouverts. Smidvi continue d’essayer de lui-même." \
      "Atención: https://$DOMAIN aún no responde. Comprueba que la dirección apunta a este servidor y que los puertos 80 y 443 están abiertos. Smidvi sigue intentándolo solo."
  fi
  if [ "$REACH" = proxy ]; then
    say "Laat je proxy https://$DOMAIN doorsturen naar $(inside), met WebSocket en X-Forwarded-For en X-Forwarded-Proto. Bij Caddy gaat dat vanzelf." \
      "Let your proxy forward https://$DOMAIN to $(inside), with WebSocket and X-Forwarded-For and X-Forwarded-Proto. Caddy does that by itself." \
      "Lass deinen Proxy https://$DOMAIN an $(inside) weiterleiten, mit WebSocket sowie X-Forwarded-For und X-Forwarded-Proto. Caddy macht das von selbst." \
      "Faites transférer https://$DOMAIN par votre proxy vers $(inside), avec WebSocket, X-Forwarded-For et X-Forwarded-Proto. Caddy le fait de lui-même." \
      "Haz que tu proxy reenvíe https://$DOMAIN a $(inside), con WebSocket, X-Forwarded-For y X-Forwarded-Proto. Caddy lo hace solo."
  fi
  if [ "$REACH" = home ]; then
    say "Zonder https is het verkeer in je netwerk te lezen, en telefoonmeldingen werken niet. Zet deze poort niet open naar internet." \
      "Without https the traffic can be read inside your network, and phone notifications do not work. Do not open this port to the internet." \
      "Ohne https lässt sich der Datenverkehr in deinem Netzwerk mitlesen, und Mitteilungen auf dem Handy funktionieren nicht. Öffne diesen Port nicht zum Internet." \
      "Sans https, le trafic peut être lu sur votre réseau et les notifications sur téléphone ne fonctionnent pas. N’ouvrez pas ce port vers Internet." \
      "Sin https, el tráfico se puede leer dentro de tu red y las notificaciones del móvil no funcionan. No abras este puerto a Internet."
  fi
  show_link
  say "Later: smidvi status, update of uninstall ($HOME/.local/bin/smidvi)." "Later: smidvi status, update or uninstall ($HOME/.local/bin/smidvi)." \
      "Später: smidvi status, update oder uninstall ($HOME/.local/bin/smidvi)." \
      "Plus tard : smidvi status, update ou uninstall ($HOME/.local/bin/smidvi)." \
      "Más adelante: smidvi status, update o uninstall ($HOME/.local/bin/smidvi)."
  if [ "$PLACE" = pc ] && [ "$YES" = 0 ] && [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && have xdg-open; then
    xdg-open "$(address)/#code=$(start_code)&rights=$RIGHTS" >/dev/null 2>&1 9>&- || true
  fi
}

# On failure or interruption, restart the previous version. Never replace
# a database while the new process could still be writing to it.
recover_update() {
  trap - EXIT INT TERM HUP
  if [ "$swapping" = 1 ] && [ -d "$BASE/app.old" ]; then
    if [ -d "$BASE/app" ]; then
      if [ "$started" = 1 ]; then halt || die "Stoppen mislukt. Back-up: $LAST_BACKUP" "Stop failed. Backup: $LAST_BACKUP" \
      "Das Stoppen ist fehlgeschlagen. Sicherung: $LAST_BACKUP" \
      "L’arrêt a échoué. Sauvegarde : $LAST_BACKUP" \
      "No se pudo detener. Copia de seguridad: $LAST_BACKUP"; fi
      rm -rf "$BASE/app.failed"
      mv "$BASE/app" "$BASE/app.failed"
    fi
    mv "$BASE/app.old" "$BASE/app"
    TAG=$before OLD_TAG=$older
    if [ "$started" = 1 ]; then put_back "$LAST_BACKUP"; fi
    if [ "$RIGHTS" = full ]; then service; fi
    save
    command_link
  fi
  if ! begin >/dev/null 2>&1 || ! healthy; then
    die "De vorige versie start niet. Back-up: $LAST_BACKUP" "Previous version failed. Backup: $LAST_BACKUP" \
      "Die vorherige Version startet nicht. Sicherung: $LAST_BACKUP" \
      "La version précédente ne démarre pas. Sauvegarde : $LAST_BACKUP" \
      "La versión anterior no se inicia. Copia de seguridad: $LAST_BACKUP"
  fi
  die "Bijwerken is niet gelukt. Je vorige versie draait weer." "The update failed. Your previous version runs again." \
      "Das Update ist fehlgeschlagen. Deine vorherige Version läuft wieder." \
      "La mise à jour a échoué. Votre version précédente fonctionne à nouveau." \
      "La actualización ha fallado. Tu versión anterior vuelve a estar en marcha."
}

# Inspect the staged package, never infer its version from the old CLI.
package_version() {
  local v=""
  if [ -f "$1/RELEASE" ]; then
    v=$(head -c 100 "$1/RELEASE")
  elif [ -f "$1/Cargo.toml" ]; then
    v=$(awk -F '"' '/^\[/{pkg=($0=="[workspace.package]")} pkg && /^version[[:space:]]*=/ {print $2; exit}' "$1/Cargo.toml")
  fi
  [[ $v =~ ^[0-9]+([.][0-9]+){2,3}(-[a-zA-Z0-9._-]+)?$ && ${#v} -le 80 ]] || return 1
  printf '%s' "$v"
}

update() (
  local before=$TAG older=$OLD_TAG swapping=0 started=0 copies current target
  current=$(package_version "$BASE/app") || current='?'
  NEW_TAG=0.11.1-$(date +%Y%m%d%H%M%S%N)
  fetch
  target=$(package_version "$BASE/app.new") || die "Doelversie onbekend. Update gestopt." "Unknown target version. Update stopped." \
      "Zielversion unbekannt. Update gestoppt." \
      "Version cible inconnue. Mise à jour arrêtée." \
      "Versión de destino desconocida. Actualización detenida."
  NEW_TAG=$target-${NEW_TAG##*-}
  head_ "Bijwerken · Smidvi $current → $target" "Updating · Smidvi $current → $target" \
      "Update · Smidvi $current → $target" \
      "Mise à jour · Smidvi $current → $target" \
      "Actualizando · Smidvi $current → $target"
  if [ "$RIGHTS" = shielded ]; then images; fi
  trap recover_update EXIT
  trap 'exit 1' INT TERM HUP
  halt
  backup
  rm -rf "$BASE/app.old"
  swapping=1
  mv "$BASE/app" "$BASE/app.old"
  mv "$BASE/app.new" "$BASE/app"
  TAG=$NEW_TAG OLD_TAG=$before
  if [ "$RIGHTS" = full ]; then programs; service; fi
  started=1
  begin >"$BASE/install.log" 2>&1
  healthy
  save
  command_link
  trap - EXIT INT TERM HUP
  if [ -n "$older" ] && [ "$RIGHTS" = shielded ]; then
    "${DOCKER[@]}" image rm "smidvi-boxes:$older" "smidvi-box:$older" "smidvi:$older" >/dev/null 2>&1 || true
  fi
  # Only rotate archives named by this installer, preserving spaces in paths.
  copies=("$BASE"/backups/[0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]-[0-9]*.??????.tar.gz)
  if (( ${#copies[@]} > 5 )); then rm -f -- "${copies[@]:0:${#copies[@]}-5}"; fi
  say "Bijgewerkt naar Smidvi $target." "Updated to Smidvi $target." \
      "Auf Smidvi $target aktualisiert." \
      "Mise à jour vers Smidvi $target terminée." \
      "Actualizado a Smidvi $target."
  show_link
)

status() {
  if healthy 2; then say "Smidvi draait op $(address)" "Smidvi is running at $(address)" \
      "Smidvi läuft unter $(address)" \
      "Smidvi fonctionne sur $(address)" \
      "Smidvi está en marcha en $(address)"; else
    say "Smidvi draait niet. Start met: smidvi start" "Smidvi is not running. Start it with: smidvi start" \
      "Smidvi läuft nicht. Starte es mit: smidvi start" \
      "Smidvi ne fonctionne pas. Démarrez-le avec : smidvi start" \
      "Smidvi no está en marcha. Inícialo con: smidvi start"
    if [ "$RIGHTS" = shielded ]; then stack logs --tail 15 --no-color 2>/dev/null || true; else journalctl --user -u "$UNIT" -n 15 --no-pager 2>/dev/null || true; fi
    return 1
  fi
}

# Include volumes kept by a previous mode (e.g. automatic HTTPS before proxy).
erase_inventory() {
  local names v owner
  if ! have docker; then
    [ "$RIGHTS" = full ] && [ "$REACH" != domain ] || die "Docker ontbreekt." "Docker is missing." \
      "Docker fehlt." \
      "Docker est absent." \
      "Falta Docker."
    say "Docker ontbreekt. Alleen lokale bestanden kunnen worden gecontroleerd." "Docker absent. Only local files can be checked." \
      "Docker fehlt. Nur lokale Dateien können geprüft werden." \
      "Docker est absent. Seuls les fichiers locaux peuvent être vérifiés." \
      "Falta Docker. Solo se pueden comprobar los archivos locales."
    return
  fi
  docker_ready || die "Controleer eerst Docker." "Check Docker first." \
      "Prüfe zuerst Docker." \
      "Vérifiez d’abord Docker." \
      "Comprueba primero Docker."
  names=$("${DOCKER[@]}" volume ls -q --filter "name=^$PROJECT-(data|tools|boxes|https|box-.+-home)$")
  for v in $names; do
    case "$v" in
      "$PROJECT"-box-*-home)
        owner=$("${DOCKER[@]}" volume inspect -f '{{index .Labels "smidvi.box"}}:{{index .Labels "smidvi.instance"}}' "$v")
        [[ $owner == 1:?* && $v == "$PROJECT-box-${owner#1:}-"*-home ]] || die "Onbekend volume: $v" "Unrecognized volume: $v" \
      "Unbekanntes Volume: $v" \
      "Volume inconnu : $v" \
      "Volumen desconocido: $v" ;;
      "$PROJECT"-data|"$PROJECT"-tools|"$PROJECT"-boxes|"$PROJECT"-https)
        owner=$("${DOCKER[@]}" volume inspect -f '{{index .Labels "com.docker.compose.project"}}:{{index .Labels "com.docker.compose.volume"}}' "$v")
        [ "$owner" = "$PROJECT:${v#"$PROJECT"-}" ] || die "Ander project: $v" "Foreign volume: $v" \
      "Volume eines anderen Projekts: $v" \
      "Volume d’un autre projet : $v" \
      "Volumen de otro proyecto: $v" ;;
      *) die "Onbekend volume: $v" "Unrecognized volume: $v" \
      "Unbekanntes Volume: $v" \
      "Volume inconnu : $v" \
      "Volumen desconocido: $v" ;;
    esac
    volumes+=("$v")
  done
}

uninstall() {
  local typed choice="" volumes=() retained=${1:-0}
  if [ "$ERASE" = 0 ] && [ "$YES" = 0 ]; then
    pick choice "$(t "Smidvi verwijderen?" "Remove Smidvi?" \
      "Smidvi entfernen?" \
      "Supprimer Smidvi ?" \
      "¿Quitar Smidvi?")" \
      "stop|$(t "Stoppen" "Cancel" \
      "Abbrechen" \
      "Annuler" \
      "Cancelar")" \
      "keep|$(t "App verwijderen, gegevens bewaren" "Remove app, keep data" \
      "App entfernen, Daten behalten" \
      "Supprimer l’application, conserver les données" \
      "Quitar la app y conservar los datos")" \
      "erase|$(t "Alles van deze installatie wissen, inclusief lokale back-ups" "Erase this installation including local backups" \
      "Alles von dieser Installation löschen, auch lokale Sicherungen" \
      "Tout effacer de cette installation, sauvegardes locales comprises" \
      "Borrar todo de esta instalación, incluidas las copias locales")"
    case "$choice" in stop) return 0 ;; erase) ERASE=1 ;; esac
  fi
  if [ "$ERASE" = 1 ]; then
    local target
    target=$(realpath -e -- "$BASE")
    [[ "$target" == /*/* && "$target" != "$(realpath "$HOME")" && ! -L "$BASE" && -O "$BASE" ]] || die "Onveilige map." "Unsafe folder." \
      "Unsicherer Ordner." \
      "Dossier non sûr." \
      "Carpeta no segura."
    [[ "$(realpath "$HOME")/" != "$target/"* ]] || die "Onveilige map." "Unsafe folder." \
      "Unsicherer Ordner." \
      "Dossier non sûr." \
      "Carpeta no segura."
    erase_inventory
    say "Definitief wissen: $target (agents, chats, koppelingen, programma's en interne back-ups)." "Permanently erase $target (agents, chats, connections, programs and internal backups)." \
      "Endgültig löschen: $target (Agenten, Chats, Verbindungen, Programme und interne Sicherungen)." \
      "Suppression définitive : $target (agents, conversations, connexions, programmes et sauvegardes internes)." \
      "Borrado definitivo: $target (agentes, chats, conexiones, programas y copias internas)."
    if (( ${#volumes[@]} )); then printf 'Docker: %s\n' "${volumes[@]}"; fi
    say "Externe kopieën en het Linux-account blijven staan." "External copies and the Linux account remain." \
      "Externe Kopien und das Linux-Konto bleiben erhalten." \
      "Les copies externes et le compte Linux sont conservés." \
      "Las copias externas y la cuenta de Linux se conservan."
    if [ "$YES" = 0 ]; then
      need_keyboard
      printf '%s ' "$(t "Typ WIS om door te gaan:" "Type ERASE to continue:" \
      "Gib zum Fortfahren ERASE ein:" \
      "Tapez ERASE pour continuer :" \
      "Escribe ERASE para continuar:")"
      read -r typed </dev/tty
      one_of "$typed" WIS ERASE || die "Er is niets veranderd." "Nothing has changed." \
      "Es wurde nichts geändert." \
      "Rien n’a changé." \
      "No ha cambiado nada."
    fi
  fi
  if [ "$retained" = 1 ]; then
    : # App and service were already removed by a keep-data uninstall.
  elif [ "$RIGHTS" = shielded ]; then
    # The computers of the agents are made by Smidvi itself, so compose does not know them.
    "${DOCKER[@]}" ps -aq --filter "name=^$PROJECT-box-" | xargs -r "${DOCKER[@]}" rm -f >/dev/null
    stack down
    "${DOCKER[@]}" network ls -q --filter "name=^$PROJECT-box-" | xargs -r "${DOCKER[@]}" network rm >/dev/null
    for typed in "$TAG" "$OLD_TAG"; do
      [ -z "$typed" ] || "${DOCKER[@]}" image rm "smidvi-boxes:$typed" "smidvi-box:$typed" "smidvi:$typed" >/dev/null 2>&1 || true
    done
  else
    user_units disable --now "$UNIT" >/dev/null
    rm -f "$UNITS/$UNIT"
    user_units daemon-reload || true
    if [ "$REACH" = domain ]; then outside down; fi
  fi
  if (( ${#volumes[@]} )); then "${DOCKER[@]}" volume rm "${volumes[@]}" >/dev/null; fi
  remove_cli_links
  if [ "$ERASE" = 1 ]; then
    rm -rf -- "$target"
    say "De installatiemap en vermelde volumes zijn gewist." "Installation folder and listed volumes erased." \
      "Der Installationsordner und die genannten Volumes wurden gelöscht." \
      "Le dossier d’installation et les volumes indiqués ont été effacés." \
      "Se han borrado la carpeta de instalación y los volúmenes indicados."
  else
    rm -rf "$BASE/app" "$BASE/app.old" "$BASE/app.new" "$BASE/app.failed"
    mv "$BASE/settings" "$BASE/settings.old"
    say "Smidvi is weg. Je gegevens staan er nog; installeer je opnieuw met dezelfde keuzes, dan gaat alles verder waar je was." \
      "Smidvi is gone. Your data is still there; install again with the same choices and everything continues where you left off." \
      "Smidvi ist entfernt. Deine Daten sind noch da; installierst du es wieder mit derselben Auswahl, geht alles dort weiter, wo du warst." \
      "Smidvi est supprimé. Vos données sont toujours là ; réinstallez avec les mêmes choix et tout reprend où vous en étiez." \
      "Smidvi se ha quitado. Tus datos siguen ahí; si lo vuelves a instalar con las mismas opciones, todo continúa donde lo dejaste."
  fi
}

main() {
  local command=install
  PLACE="" RIGHTS="" REACH="" DOMAIN="" BIND="" PROXY="" PORT="" TAG="" OLD_TAG="" NET="" ZONE="" PROJECT="" PROGRAMS="" ERASE=0 NEW_TAG=""
  [ -z "${SMIDVI_LANG:-}" ] || LANGUAGE=$SMIDVI_LANG
  if [ "$(basename "$0")" = smidvi ] || [ "$(basename "$0")" = smidvi-server ]; then command=help; fi
  while [ $# -gt 0 ]; do
    case "$1" in
      install|update|status|link|start|stop|backup|uninstall|help) command=$1 ;;
      -h|--help) command=help ;;
      -y|--yes) YES=1 ;;
      --fresh) FRESH=1 ;;
      --erase-data) ERASE=1 ;;
      --place|--rights|--reach|--domain|--bind|--proxy|--port|--programs|--lang)
        [ $# -ge 2 ] || die "Na $1 hoort nog iets." "Something is missing after $1." \
      "Nach $1 fehlt ein Wert." \
      "Il manque une valeur après $1." \
      "Falta un valor después de $1."
        case "$1" in
          --lang) one_of "$2" nl en de fr es || die "--lang: nl, en, de, fr, es." "--lang: nl, en, de, fr, es." \
      "--lang: en, nl, de, fr, es." \
      "--lang : en, nl, de, fr, es." \
      "--lang: en, nl, de, fr, es."; LANGUAGE=$2 ASKED_LANGUAGE=$2 ;;
          --programs) one_of "$2" yes no || die "--programs is yes of no." "--programs is yes or no." \
      "--programs: yes, no." \
      "--programs : yes, no." \
      "--programs: yes, no."; PROGRAMS=$2 ;;
          *) local name=${1#--}; printf -v "${name^^}" '%s' "$2" ;;
        esac
        shift ;;
      *) usage >&2; die "Onbekend: $1" "Unknown: $1" \
      "Unbekannt: $1" \
      "Inconnu : $1" \
      "Desconocido: $1" ;;
    esac
    shift
  done
  case "$command" in
    help)
      if [ "$(basename "$0")" = smidvi-server ]; then migrate_cli_link; fi
      usage
      return ;;
  esac
  case "$command" in
    install|uninstall|start|stop|update|backup)
      mkdir -p "$BASE"
      exec 9>"$BASE/.install.lock"
      flock -n 9 || die "Er loopt al een installatie of beheeropdracht." "Another installation or maintenance command is running." \
      "Es läuft bereits eine andere Installation oder Wartung." \
      "Une autre installation ou opération de maintenance est en cours." \
      "Ya hay otra instalación o tarea de mantenimiento en curso."
      ;;
  esac
  case "$command" in
    install) install; return ;;
  esac
  if [ "$command" = uninstall ] && [ "$ERASE" = 1 ] && [ ! -e "$BASE/settings" ] && [ -f "$BASE/settings.old" ] && [ ! -e "$BASE/app" ]; then
    local language=${ASKED_LANGUAGE:-}
    # Read only plain identifiers from the retained file, never execute it.
    local key val
    while IFS='=' read -r key val; do
      case "$key" in PROJECT|RIGHTS|REACH|LANGUAGE) printf -v "$key" '%s' "$val" ;; esac
    done < "$BASE/settings.old"
    check_project
    one_of "$RIGHTS" full shielded || die "Onbekende installatie." "Unknown installation." \
      "Unbekannte Installation." \
      "Installation inconnue." \
      "Instalación desconocida."
    LANGUAGE=${language:-$LANGUAGE}
    uninstall 1
    return
  fi
  load
  if [ "$command" != uninstall ] && [ "$command" != update ]; then migrate_cli_link; fi
  if [ "$RIGHTS" = shielded ] || [ "$REACH" = domain ]; then need_docker; fi
  case "$command" in
    backup) manual_backup ;;
    start) begin; healthy && show_link ;;
    stop) halt; say "Smidvi is gestopt." "Smidvi has stopped." \
      "Smidvi wurde gestoppt." \
      "Smidvi est arrêté." \
      "Smidvi se ha detenido." ;;
    link) show_link ;;
    *) "$command" ;;
  esac
}

# The whole file is read before anything runs, so a broken download does nothing.
main "$@"
