# bash completion for the Anibeam watch together relay.

_anibeam_relay() {
  local cur prev
  cur="${COMP_WORDS[COMP_CWORD]}"
  prev="${COMP_WORDS[COMP_CWORD-1]}"
  case "$prev" in
    --listen) COMPREPLY=($(compgen -W "127.0.0.1:8795 0.0.0.0:8795" -- "$cur")); return ;;
    --per-address) COMPREPLY=($(compgen -W "64 0" -- "$cur")); return ;;
    --connections) COMPREPLY=($(compgen -W "900 0" -- "$cur")); return ;;
  esac
  COMPREPLY=($(compgen -W "--listen --per-address --connections --help --version" -- "$cur"))
}
complete -F _anibeam_relay anibeam-relay
