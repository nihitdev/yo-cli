_yoo() {
  local current previous command i skip
  COMPREPLY=()
  current="${COMP_WORDS[COMP_CWORD]}"
  previous="${COMP_WORDS[COMP_CWORD-1]}"
  command=""
  skip=0
  for ((i=1; i<COMP_CWORD; i++)); do
    if ((skip)); then skip=0; continue; fi
    case "${COMP_WORDS[i]}" in
      -C|--directory) skip=1 ;;
      --directory=*) ;;
      -*) ;;
      *) command="${COMP_WORDS[i]}"; break ;;
    esac
  done
  if [[ "$previous" == "-C" || "$previous" == "--directory" ]]; then
    COMPREPLY=( $(compgen -d -- "$current") )
    return
  fi

  if [[ "$previous" == "completions" ]]; then
    COMPREPLY=( $(compgen -W "bash zsh fish powershell" -- "$current") )
    return
  fi

  if [[ "$previous" == "--theme" ]]; then
    COMPREPLY=( $(compgen -W "neon ocean mono dracula tokyo-night gruvbox nord rose-pine catppuccin" -- "$current") )
    return
  fi

  case "$command" in
    fetch|status)
      COMPREPLY=( $(compgen -W "--json --no-art --plain --theme" -- "$current") ) ;;
    project)
      COMPREPLY=( $(compgen -W "--all --json --no-art --plain --theme -C --directory" -- "$current") ) ;;
    doctor)
      COMPREPLY=( $(compgen -W "--all --json -C --directory" -- "$current") ) ;;
    snapshot)
      COMPREPLY=( $(compgen -W "list compare --current --json -C --directory" -- "$current") ) ;;
    session)
      COMPREPLY=( $(compgen -W "--minutes" -- "$current") ) ;;
    *)
      COMPREPLY=( $(compgen -W "init config doctor edit fetch status project snapshot session tip tips completions version help -C --directory --fast --no-art --plain --name --theme -h --help -V --version" -- "$current") ) ;;
  esac
}
complete -F _yoo yoo
