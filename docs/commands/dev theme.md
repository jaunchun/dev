# dev theme

```
dev theme list | use [NAME] | path | new NAME | preview [NAME] | check FILE
```

- `new NAME` copies the default theme to `~/.dev/themes/NAME.lua` with the header renamed, ready to edit.
- `preview` shows a sample popup (with a fake diffstat) in the active theme or the named one. Edit, preview, repeat.
- `check FILE` parses a theme file and reports the first mistake with the file and key name.
- `use` validates the theme, then writes `[ui] theme` in the config.

A file in `~/.dev/themes` with a built-in's name overrides it. A broken theme never blocks dev: it prints one warning and uses the built-in look. Full guide: [[Writing a Theme]], every key: [[Theme Reference]]. Code: [[ui-theme]].
