# integration-editors

`src/integrations/editors.rs`. Detection order for `editor = "auto"`: `code`, `codium`, `rustrover`, `idea`, `clion`, `pycharm`, `webstorm`, `zed`, `nvim`. `open` starts GUI editors detached with the folder path, and terminal editors (`nvim`, `vim`, `nano`) in the foreground. Used by [[dev open]] and [[dev config]]. JetBrains launchers must be on PATH (the Toolbox app can create them).
