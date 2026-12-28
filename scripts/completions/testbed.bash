# bash completion for scripts/testbed. Install as
# ~/.local/share/bash-completion/completions/testbed.

_testbed() {
    local cur prev words cword
    _init_completion || return
    local cmd="${words[1]}"
    case "$prev" in
    --on) COMPREPLY=($(compgen -W "linux windows macos android iphone" -- "$cur")); return ;;
    --out) _filedir -d; return ;;
    --build|--ref) return ;;
    esac
    if ((cword == 1)); then
        COMPREPLY=($(compgen -W "run drive get list --help" -- "$cur"))
        return
    fi
    local options="--build --on --ref --out --no-wait --help"
    case "$cmd" in
    run)
        if [[ "$cur" == -* ]]; then COMPREPLY=($(compgen -W "$options" -- "$cur"))
        else COMPREPLY=($(compgen -W "$("${words[0]}" list 2>/dev/null | awk '{print $1; print $2}' | sort -u)" -- "$cur")); fi ;;
    drive)
        if [[ "$cur" == -* ]]; then COMPREPLY=($(compgen -W "$options" -- "$cur")); else _filedir json; fi ;;
    get)
        if [[ "$cur" == -* ]]; then COMPREPLY=($(compgen -W "--out --help" -- "$cur"))
        else COMPREPLY=($(compgen -W "$(gh run list --workflow testbed.yml --limit 15 --json databaseId --jq '.[].databaseId' 2>/dev/null)" -- "$cur")); fi ;;
    esac
}
complete -F _testbed testbed
